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


def rows(d, arch):
    return [*d["decode" + arch], d["ride" + arch]]


def ratios(d, arch, other=None):
    """How many times as fast heic-rs is as `other`, or as the fastest other decoder, on each file."""
    rest = lambda r: [v for n, v in r["ms"].items() if n == other or (other is None and not n.startswith("heic-rs"))]
    return [min(rest(r)) / r["ms"]["heic-rs"] for r in rows(d, arch)]


def span(values):
    return f"{min(values):.2f} to {max(values):.2f}"


def decode_alt(d, arch, name):
    each = (f'{r["file"].split(",")[0].removesuffix(".heic")} {ms(r["ms"]["heic-rs"]).removesuffix(" ms")} against '
            f'{ms(r["ms"]["heic-rs"] * q)}' for r, q in zip(rows(d, arch), ratios(d, arch)))
    return f"Decode time on {name}, heic-rs against the fastest other pure-Rust decoder: " + ", ".join(each)


def native_claims(d):
    color = next(r for r in d["color"] if r["case"] == "2048x1536 4:2:0 Rgb8")
    spans = [f"{span(ratios(d, '_arm64'))} times", f"{span(ratios(d, ''))} times"]
    versions = [f"{name} {version}" for name, version in d["versions"].items()]
    return {
        "README.md": [f'alt="{decode_alt(d, "", "x86-64")}"', f'alt="{decode_alt(d, "_arm64", "arm64")}"', *spans,
                      f'| {ms(color["after_ms"])} | the crate\'s first kernel: {ms(color["before_ms"])} | {color["before_ms"] / color["after_ms"]:.1f}× faster |'],
        "docs/BENCHMARKS.md": [d["method"], *spans,
                               f'from {ms(color["before_ms"])} to {ms(color["after_ms"])}, {color["before_ms"] / color["after_ms"]:.1f}x'],
        "llms.txt": [*spans, *versions],
    }


def browser_claims(results, table):
    pick = {(r["build"], r["image"], r["decoder"]): r for r in results}
    get = lambda build, image, decoder: pick[build, f"{image}.heic", decoder]
    ours, theirs = (get("simd", "photo-2048", d) for d in ("heic-rs", "libheif-js"))
    small_ours, small_theirs = (get("simd", "checker-1024", d) for d in ("heic-rs", "libheif-js"))
    b = lambda image, decoder: get("baseline", image, decoder)["warmMs"]
    ratio = f'{float(theirs["warmMs"]) / float(ours["warmMs"]):.1f}×'
    verdict = [
        f'({small_ours["warmMs"]} against {small_theirs["warmMs"]} ms on the 1 MP image, {ours["warmMs"]} against {theirs["warmMs"]} ms',
        f'({b("checker-1024", "heic-rs")} against {b("checker-1024", "libheif-js")} ms, {b("photo-2048", "heic-rs")} against {b("photo-2048", "libheif-js")} ms)',
    ]
    return {"README.md": [f'**{ratio} faster** than `libheif-js`', f'decode-{ratio.replace("×", "%C3%97")}%20faster%20than%20libheif--js-',
                          f'| {ours["warmMs"]} ms | libheif-js {theirs["version"]}: {theirs["warmMs"]} ms | {ratio} faster, a seventh of the download |'],
            "docs/BENCHMARKS.md": [table], "bench/browser/README.md": [table, *verdict],
            "llms.txt": [f'{ours["warmMs"]} ms against {theirs["warmMs"]} ms', f'libheif-js {theirs["version"]}'],
            "assets/og-image.svg": [f'{ratio} faster than libheif in the browser', f'>{ratio} faster</text>']}


def version_claims(version, competitor):
    downloads = f'{competitor["weeklyDownloads"]["count"]:,}'
    minor = ".".join(version.split(".")[:2])
    return {"CITATION.cff": [f'version: "{version}"'], "llms.txt": [f"Version: {version},"],
            "README.md": [f"**Status.** Version {version},", f'heic-rs = "={version}" # exact', f'+ heic-rs = "={version}" ```'],
            "SECURITY.md": [f"latest published {minor}.x release", f"| {minor}.x | yes |"],
            "refresh.toml": [f'"+ heic-rs = \\"={version}\\""'],
            "bench/browser/README.md": [f"({downloads} downloads"]}


def main():
    d = json.loads((ROOT / "benches" / "results.json").read_text())
    node = lambda *a: subprocess.run(["node", "bench/browser/summary.mjs", *a], cwd=ROOT, check=True,
                                     capture_output=True, text=True).stdout.strip()
    results = json.loads(node("--json"))
    version = re.search(r'^version = "(.+)"$', (ROOT / "Cargo.toml").read_text(), re.M).group(1)
    bad = []
    competitor = json.loads((ROOT / "demo" / "competitor.json").read_text())
    for claims in (native_claims(d), browser_claims(results, node()), version_claims(version, competitor)):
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
