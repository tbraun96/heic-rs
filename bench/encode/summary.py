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


def against(row, base):
    if row is base:
        return "1.0x"
    return f'{row["ms"] / base["ms"]:.1f}x slower' if row["ms"] >= base["ms"] else f'{base["ms"] / row["ms"]:.1f}x faster'


def lossless_table(med, which):
    rows = aggregate(med, "lossless", None, which)
    base = ours(rows)
    lines = ["| Encoder | Configuration | Total time | MP/s | vs heic-rs | Total size | Size vs heic-rs | Exact |",
             "|---|---|---:|---:|---:|---:|---:|---:|"]
    for r in rows:
        lines.append(
            f'| {r["encoder"]} {r["version"]} | {r["config"]} | {fmt_ms(r["ms"])} | {r["mps"]:.1f} | '
            f'{against(r, base)} | {r["bytes"] / 1e6:.2f} MB | {r["bytes"] / base["bytes"]:.3f} | {r["exact"]}/{r["images"]} |')
    return "\n".join(lines)


def lossy_table(med, quality, which):
    rows = aggregate(med, "lossy", quality, which)
    base = ours(rows)
    lines = ["| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |",
             "|---|---|---:|---:|---:|---:|"]
    for r in rows:
        psnr = "decode failed" if r["psnr"] is None else f'{r["psnr"]:.2f} dB'
        lines.append(f'| {r["encoder"]} {r["version"]} | {r["config"]} | {fmt_ms(r["ms"])} | {against(r, base)} | '
                     f'{r["bytes"] / 1e3:,.0f} KB | {psnr} |')
    return "\n".join(lines)


def matched(med, qualities, anchor_q, which):
    """heic-rs at quality `anchor_q`, and each encoder at the quality that comes nearest to its PSNR."""
    points = collections.defaultdict(list)
    for q in qualities:
        for r in aggregate(med, "lossy", q, which):
            if "1 thread" not in r["config"] and r["psnr"] is not None:
                family = re.sub(r"\bq(p)?\d+", lambda m: "qp" if m.group(1) else "q", r["config"])
                points[(r["encoder"], family)].append((q, r))
    anchor = next(r for q, r in points[("heic-rs", "q")] if q == anchor_q)
    rows = [anchor if family == ("heic-rs", "q") else min((r for _, r in pts), key=lambda r: abs(r["psnr"] - anchor["psnr"]))
            for family, pts in points.items()]
    return anchor, sorted(rows, key=lambda r: r["ms"])


def matched_table(med, qualities, anchor_q, which):
    anchor, rows = matched(med, qualities, anchor_q, which)
    lines = ["| Encoder | Setting | Mean RGB PSNR | Total size | Total time | vs heic-rs |", "|---|---|---:|---:|---:|---:|"]
    for r in rows:
        lines.append(f'| {r["encoder"]} {r["version"]} | {r["config"]} | {r["psnr"]:.2f} dB | {r["bytes"] / 1e3:,.0f} KB | '
                     f'{fmt_ms(r["ms"])} | {against(r, anchor)} |')
    return "\n".join(lines)


def headline(med, qualities, anchor_q):
    """Against the fastest other pure-Rust encoder: lossy at matched quality, and lossless."""
    other = lambda r: r["encoder"] not in ("heic-rs", "libheif + x265")
    anchor, rows = matched(med, qualities, anchor_q, "Kodak")
    lossy = next(r for r in rows if other(r))
    rows = aggregate(med, "lossless", None, "Kodak")
    base = ours(rows)
    exact = next(r for r in rows if other(r) and r["exact"] == r["images"] and "pcm" not in r["config"])
    size = exact["bytes"] / base["bytes"] - 1
    return (f"Encodes lossy HEIC **{lossy['ms'] / anchor['ms']:.1f}× as fast** as the next pure-Rust encoder at the same "
            f"quality ({lossy['encoder']} {lossy['version']}, Kodak suite);\nlossless, {exact['encoder']} is {against(exact, base)} "
            f"than heic-rs, with files {abs(size):.0%} {'smaller' if size < 0 else 'larger'}.")


def readme_row(med, anchor_q, qualities):
    anchor, rows = matched(med, qualities, anchor_q, "Kodak")
    best = next(r for r in rows if r["encoder"] not in ("heic-rs", "libheif + x265"))
    return (f'| Lossy encode at matched quality, Kodak suite (24 images) | {fmt_ms(anchor["ms"])} | {best["encoder"]} {best["version"]} '
            f'({best["config"]}): {fmt_ms(best["ms"])} | {best["ms"] / anchor["ms"]:.1f}× faster | [encoding](docs/BENCHMARKS.md#encoding) |')


def blocks(rows, med):
    qualities = sorted({r["quality"] for r in rows if r["quality"] is not None})
    machine = rows[0]["machine"]
    lossless = (f"Kodak suite, 24 images:\n\n{lossless_table(med, 'Kodak')}\n\n"
                f"The repository's synthetic photo, gradient and checkerboard:\n\n{lossless_table(med, 'synthetic')}")
    lossy = "\n\n".join(f"Quality {q} (QP {round(51 * (100 - q) / 100)} for encoders that take a QP), Kodak suite:\n\n"
                        f"{lossy_table(med, q, 'Kodak')}" for q in qualities)
    anchor = 70
    lossy_matched = (f"Lossy at matched quality, Kodak suite: for each encoder, the setting (of qualities "
               f"{', '.join(map(str, qualities))}) whose PSNR is nearest heic-rs's at quality {anchor}:"
               f"\n\n{matched_table(med, qualities, anchor, 'Kodak')}")
    summary = f"Lossless, Kodak suite (24 images):\n\n{lossless_table(med, 'Kodak')}\n\n{lossy_matched}"
    return {"row": readme_row(med, anchor, qualities), "encode-headline": headline(med, qualities, anchor), "encode-summary": summary, "encode-lossless": lossless, "encode-lossy": f"{lossy_matched}\n\n{lossy}",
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
        if path == ROOT / "README.md":
            new = re.sub(r"^\| (Lossless|Lossy) encode.*$", lambda m: b["row"], new, flags=re.M)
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
