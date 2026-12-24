#!/usr/bin/env python3
"""Print the encoder benchmark's tables from results.jsonl, and keep the READMEs in step with them.

    python3 bench/encode/summary.py            # print the tables
    python3 bench/encode/summary.py --write    # rewrite the marked blocks in the READMEs
    python3 bench/encode/summary.py --check    # fail if a marked block is stale (CI)

Times are medians of the timed rounds (the warm-up round is discarded), summed over the images of
a corpus, so a corpus total is the time to encode every image of it once. Sizes are summed; PSNR is
over RGB, averaged over the images; "exact" counts images whose decode equals the source byte for
byte. Ratios are against heic-rs with its default threading.
"""

import collections
import json
import pathlib
import re
import statistics
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
TARGETS = {
    ROOT / "README.md": ("encode-headline",),
    ROOT / "docs" / "BENCHMARKS.md": ("encode-summary",),
    HERE / "README.md": ("encode-lossless", "encode-lossy", "encode-machine"),
}


def load():
    rows = [json.loads(line) for line in (HERE / "results.jsonl").read_text().splitlines() if line.strip()]
    times, results = collections.defaultdict(list), {}
    for r in rows:
        key = (r["encoder"], r["config"], r["mode"], r["quality"], r["image"])
        if r["phase"] == "time":
            times[key].extend(r["ms"])
        else:
            results[key] = r
    return rows, {k: (statistics.median(v), results[k]) for k, v in times.items()}


def corpus(image):
    return "Kodak" if image.startswith("kodim") else "synthetic"


def aggregate(med, mode, quality, which):
    groups = collections.defaultdict(list)
    for (enc, cfg, m, q, image), (ms, res) in med.items():
        if m == mode and q == quality and corpus(image) == which:
            groups[(enc, cfg)].append((image, ms, res))
    out = []
    for (enc, cfg), items in groups.items():
        pixels = sum(r["width"] * r["height"] for _, _, r in items)
        total = sum(ms for _, ms, _ in items)
        psnrs = [r["psnr"] for _, _, r in items if r["psnr"] is not None]
        out.append({
            "encoder": enc, "version": items[0][2]["version"], "config": cfg, "images": len(items),
            "ms": total, "mps": pixels / total / 1e3, "bytes": sum(r["bytes"] for _, _, r in items),
            "exact": sum(1 for _, _, r in items if r["exact"]), "psnr": statistics.mean(psnrs) if psnrs else None,
            "failed": sum(1 for _, _, r in items if r["decoded_by"].startswith("failed")),
        })
    return sorted(out, key=lambda r: r["ms"])


def ours(rows):
    return next(r for r in rows if r["encoder"] == "heic-rs" and "thread" not in r["config"])


def fmt_ms(v):
    return f"{v:,.0f} ms" if v >= 100 else f"{v:.1f} ms"


def lossless_table(med, which):
    rows = aggregate(med, "lossless", None, which)
    base = ours(rows)
    lines = ["| Encoder | Configuration | Total time | MP/s | vs heic-rs | Total size | Size vs heic-rs | Exact |",
             "|---|---|---:|---:|---:|---:|---:|---:|"]
    for r in rows:
        lines.append(
            f'| {r["encoder"]} {r["version"]} | {r["config"]} | {fmt_ms(r["ms"])} | {r["mps"]:.1f} | '
            f'{r["ms"] / base["ms"]:.1f}x slower |'.replace("| 1.0x slower |", "| 1.0x |") +
            f' {r["bytes"] / 1e6:.2f} MB | {r["bytes"] / base["bytes"]:.3f} | {r["exact"]}/{r["images"]} |')
    return "\n".join(lines)


def lossy_table(med, quality, which):
    rows = aggregate(med, "lossy", quality, which)
    base = ours(rows)
    lines = ["| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |",
             "|---|---|---:|---:|---:|---:|"]
    for r in rows:
        ratio = "1.0x" if r is base else f'{r["ms"] / base["ms"]:.1f}x slower' if r["ms"] >= base["ms"] else f'{base["ms"] / r["ms"]:.1f}x faster'
        psnr = "decode failed" if r["psnr"] is None else f'{r["psnr"]:.2f} dB'
        lines.append(f'| {r["encoder"]} {r["version"]} | {r["config"]} | {fmt_ms(r["ms"])} | {ratio} | '
                     f'{r["bytes"] / 1e3:,.0f} KB | {psnr} |')
    return "\n".join(lines)


def matched_table(med, qualities, anchor_q, which):
    """At heic-rs's PSNR for `anchor_q`, each encoder's nearest quality point."""
    points = collections.defaultdict(list)
    for q in qualities:
        for r in aggregate(med, "lossy", q, which):
            if "1 thread" not in r["config"] and r["psnr"] is not None:
                family = re.sub(r"\bq(p)?\d+", lambda m: "qp" if m.group(1) else "q", r["config"])
                points[(r["encoder"], r["version"], family)].append((q, r))
    anchor = next(r for q, r in points[("heic-rs", next(r["version"] for r in aggregate(med, "lossy", anchor_q, which)
                                                       if r["encoder"] == "heic-rs"), "q")] if q == anchor_q)
    rows = []
    for (enc, version, family), pts in points.items():
        q, r = min(pts, key=lambda p: abs(p[1]["psnr"] - anchor["psnr"]))
        rows.append((r["ms"], enc, version, r))
    lines = [f"| Encoder | Setting | Mean RGB PSNR | Total size | Total time | vs heic-rs |", "|---|---|---:|---:|---:|---:|"]
    for _, enc, version, r in sorted(rows, key=lambda t: t[0]):
        ratio = "1.0x" if r is anchor else f'{r["ms"] / anchor["ms"]:.1f}x slower'
        lines.append(f'| {enc} {version} | {r["config"]} | {r["psnr"]:.2f} dB | {r["bytes"] / 1e3:,.0f} KB | '
                     f'{fmt_ms(r["ms"])} | {ratio} |')
    return "\n".join(lines)


def headline(med):
    """The fastest other pure-Rust encoder that compresses losslessly, against heic-rs."""
    rows = aggregate(med, "lossless", None, "Kodak")
    base = ours(rows)
    others = [r for r in rows if r["encoder"] not in ("heic-rs", "libheif + x265") and r["exact"] == r["images"]
              and "pcm" not in r["config"]]
    best = min(others, key=lambda r: r["ms"])
    return (f"Encodes lossless HEIC **{best['ms'] / base['ms']:.1f}× faster** than the fastest other pure-Rust "
            f"encoder ({best['encoder']} {best['version']}, {best['config']}) on the Kodak suite.")


def blocks(rows, med):
    qualities = sorted({r["quality"] for r in rows if r["quality"] is not None})
    machine = rows[0]["machine"]
    lossless = (f"Kodak suite, 24 images:\n\n{lossless_table(med, 'Kodak')}\n\n"
                f"The repository's synthetic photo, gradient and checkerboard:\n\n{lossless_table(med, 'synthetic')}")
    lossy = "\n\n".join(f"Quality {q} (QP {round(51 * (100 - q) / 100)} for encoders that take a QP), Kodak suite:\n\n"
                        f"{lossy_table(med, q, 'Kodak')}" for q in qualities)
    anchor = 70
    matched = (f"Lossy at matched quality, Kodak suite: for each encoder, the setting (of qualities "
               f"{', '.join(map(str, qualities))}) whose PSNR is nearest heic-rs's at quality {anchor}:"
               f"\n\n{matched_table(med, qualities, anchor, 'Kodak')}")
    summary = f"Lossless, Kodak suite (24 images):\n\n{lossless_table(med, 'Kodak')}\n\n{matched}"
    return {"encode-headline": headline(med), "encode-summary": summary, "encode-lossless": lossless, "encode-lossy": f"{matched}\n\n{lossy}",
            "encode-machine": f"Measured on {machine}, run {rows[0]['run']}."}


def main():
    rows, med = load()
    b = blocks(rows, med)
    mode = sys.argv[1] if len(sys.argv) > 1 else None
    if mode is None:
        for name, text in b.items():
            print(f"## {name}\n\n{text}\n")
        return
    stale = []
    for path, names in TARGETS.items():
        text = path.read_text()
        new = text
        for name in names:
            pattern = re.compile(rf"(<!-- {name}:start -->\n).*?(<!-- {name}:end -->)", re.S)
            if not pattern.search(new):
                sys.exit(f"{path}: no {name} block")
            new = pattern.sub(lambda m: m.group(1) + b[name] + "\n" + m.group(2), new)
        if new != text:
            stale.append(path)
            if mode == "--write":
                path.write_text(new)
    if mode == "--check" and stale:
        for p in stale:
            print(f"STALE: {p.relative_to(ROOT)} disagrees with bench/encode/results.jsonl; "
                  "run python3 bench/encode/summary.py --write", file=sys.stderr)
        sys.exit(1)
    print("encoder tables agree with bench/encode/results.jsonl" if mode == "--check" else f"wrote {len(stale)} file(s)")


if __name__ == "__main__":
    main()
