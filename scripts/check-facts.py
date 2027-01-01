#!/usr/bin/env python3
"""Hold every derived number the repository states in prose to the file it comes from.

benches/results.json (native), bench/browser/results.jsonl (via `node bench/browser/summary.mjs
--json`) and Cargo.toml (the version) are the sources. Each claim below is the exact text a file
must contain, built from those sources, so a re-measurement or a release that is not carried into
the prose fails CI instead of leaving the README contradicting its own tables. scripts/bench-graph.py
checks the native tables; this checks the sentences, the alt texts and the browser table.

    python3 scripts/check-facts.py
"""

import importlib.util
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("bench_graph", ROOT / "scripts" / "bench-graph.py")
bench_graph = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench_graph)
ms = bench_graph.ms


def bare(v):
    return ms(v).replace(" ms", "")


def stem(f):
    return f.removesuffix(".heic")


def native_claims(d):
    dec = {r["file"]: r for r in d["decode"]}
    par = {r["file"]: r for r in d["parallel"]}
    photo, flat = dec["photo-2048.heic"], dec["flat-64.heic"]
    ratio = lambda r: f'{r["theirs_ms"] / r["ours_ms"]:.2f}'
    speedup = lambda r: f'{r["serial_ms"] / r["pooled_ms"]:.1f}'
    decode_alt = "Decode time against the AGPL heic crate, whole file to RGB8: " + ", ".join(
        f'{stem(r["file"])} {bare(r["ours_ms"])} against {bare(r["theirs_ms"])} ms ({ratio(r)}x faster)'
        for r in d["decode"])
    parallel_alt = "Thread pool speed-up: " + ", ".join(
        f'{stem(r["file"])} {speedup(r)}x ({r["tiles"]} tile{"s" if r["tiles"] != 1 else ""})'
        for r in d["parallel"])
    tiles = {r["tiles"]: speedup(r) for r in d["parallel"]}
    return {
        "README.md": [
            f'**{ratio(photo)}× faster**', f'alt="{decode_alt}"', f'alt="{parallel_alt}"',
            f'decode-{ratio(photo)}%C3%97%20faster%20than%20heic%20',
            f'| {bare(photo["ours_ms"])} ms | `heic` 0.1.6: {bare(photo["theirs_ms"])} ms | {ratio(photo)}× faster |',
            f'in **{bare(photo["ours_ms"])} ms**', f'against {bare(photo["theirs_ms"])} ms for the AGPL crate, {ratio(photo)}x',
            f'it is {bare(flat["ours_ms"])} against {bare(flat["theirs_ms"])} ms, {ratio(flat)}x',
        ],
        "docs/BENCHMARKS.md": [d["method"], f'four tiles give {tiles[4]}x, twelve give {tiles[12]}x'],
        "llms.txt": [
            f'RGB8 in {bare(photo["ours_ms"])} ms', f'against {bare(photo["theirs_ms"])} ms for the AGPL heic crate -- {ratio(photo)}x',
            f'{tiles[4]}x from four', f'tiles, {tiles[12]}x from twelve',
            *[f'{r["file"]:<20}{r["pixels"]:<12}{ms(r["ours_ms"]):<11}{ms(r["theirs_ms"])}' for r in d["decode"]],
        ],
        "assets/og-image.svg": [f'{ratio(photo)}× faster than the heic crate', f'>{ratio(photo)}× faster</text>'],
        "docs/announcing-0.1.5.md": [f'{bare(photo["ours_ms"])} ms', f'{bare(photo["theirs_ms"])} ms', f'{ratio(photo)}× faster'],
    }


def browser_claims(rows, table):
    pick = {(r["build"], r["image"], r["decoder"]): r for r in rows}
    s = lambda image, dec: pick[("simd", image, dec)]
    p_ours, p_theirs = s("photo-2048.heic", "heic-rs"), s("photo-2048.heic", "libheif-js")
    c_ours, c_theirs = s("checker-1024.heic", "heic-rs"), s("checker-1024.heic", "libheif-js")
    b = lambda image, dec: pick[("baseline", image, dec)]
    verdict = [
        f'({c_ours["warmMs"]} against {c_theirs["warmMs"]} ms on the 1 MP image, {p_ours["warmMs"]} against {p_theirs["warmMs"]} ms',
        f'({b("checker-1024.heic", "heic-rs")["warmMs"]} against {b("checker-1024.heic", "libheif-js")["warmMs"]} ms, '
        f'{b("photo-2048.heic", "heic-rs")["warmMs"]} against {b("photo-2048.heic", "libheif-js")["warmMs"]} ms)',
    ]
    kb = lambda r: f'{round(r["gzipBytes"] / 1024)} KB'
    article = [f'{p_ours["warmMs"]} ms against {p_theirs["warmMs"]} ms', f'{p_ours["coldMs"]} ms against {p_theirs["coldMs"]} ms',
               f'{c_ours["warmMs"]} against {c_theirs["warmMs"]} ms', f'{kb(p_ours)} gzipped against {kb(p_theirs)}',
               f'within {p_theirs["psnrDb"]} dB PSNR', f'{p_theirs["package"]}) {p_theirs["version"]}']
    readme = f'| {p_ours["warmMs"]} ms | libheif-js {p_theirs["version"]}: {p_theirs["warmMs"]} ms |'
    return {"README.md": [readme], "docs/BENCHMARKS.md": [table], "bench/browser/README.md": [table, *verdict],
            "docs/announcing-0.1.5.md": article}


def version_claims(version, competitor):
    downloads = f'{competitor["weeklyDownloads"]["count"]:,}'
    minor = ".".join(version.split(".")[:2])
    return {"CITATION.cff": [f'version: "{version}"'], "llms.txt": [f"Version: {version},"],
            "README.md": [f"**Status.** Version {version},", f'heic-rs = "={version}" # exact', f'+ heic-rs = "={version}" ```'],
            "SECURITY.md": [f"latest published {minor}.x release", f"| {minor}.x | yes |"],
            "refresh.toml": [f'"+ heic-rs = \\"={version}\\""'],
            "docs/announcing-0.1.5.md": [f"{downloads} npm downloads"], "bench/browser/README.md": [f"({downloads} downloads"]}


def main():
    d = json.loads((ROOT / "benches" / "results.json").read_text())
    node = lambda *a: subprocess.run(["node", "bench/browser/summary.mjs", *a], cwd=ROOT, check=True,
                                     capture_output=True, text=True).stdout.strip()
    rows = json.loads(node("--json"))
    version = re.search(r'^version = "(.+)"$', (ROOT / "Cargo.toml").read_text(), re.M).group(1)
    bad = []
    competitor = json.loads((ROOT / "demo" / "competitor.json").read_text())
    for claims in (native_claims(d), browser_claims(rows, node()), version_claims(version, competitor)):
        for file, wanted in claims.items():
            text = re.sub(r"\s*\n\s*", " ", (ROOT / file).read_text())
            for want in wanted:
                if re.sub(r"\s*\n\s*", " ", want) not in text:
                    bad.append(f"{file}: does not say {want!r}")
    for b in bad:
        print("MISMATCH: " + b, file=sys.stderr)
    if bad:
        sys.exit(1)
    print("every stated number agrees with its source")


if __name__ == "__main__":
    main()
