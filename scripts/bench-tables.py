#!/usr/bin/env python3
"""Fill benches/results.json from a run of the Measure workflow, and docs/BENCHMARKS.md's tables from it.

    gh run download <run> -D /tmp/measured
    python3 scripts/bench-tables.py --import /tmp/measured <run>   # results.json and the browser results
    python3 scripts/bench-tables.py --write                        # the marked tables
    python3 scripts/bench-tables.py --check                        # fail if a marked table is stale (CI)
"""

import importlib.util
import json
import pathlib
import re
import shutil
import statistics
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "benches" / "results.json"
PAGE = ROOT / "docs" / "BENCHMARKS.md"
X86, ARM = "ubuntu-latest", "ubuntu-24.04-arm"
TILES = {"flat-64.heic": 1, "gradient-512.heic": 1, "checker-1024.heic": 4, "photo-2048.heic": 12}
CONTAINER = {"flat-64.heic": "single item", "checker-1024.heic": "2x2 grid", "photo-2048.heic": "3x4 grid, 13 items"}
COMPOSED = {"2x2 -> 1024x1024": "2x2 tiles into 1024x1024", "3x4 -> 2048x1536": "3x4 tiles into 2048x1536",
            "6x8 -> 4032x3024": "6x8 tiles into 4032x3024 (the iPhone shape)"}
ONE = "heic-rs, one thread"
COLOR = ["4:2:0 8bit Rgb8", "4:2:0 8bit Rgba8", "4:2:0 8bit Gray8", "4:4:4 8bit Rgb8", "4:2:0 10bit Rgb8", "4:2:0 8bit Rgb16"]


spec = importlib.util.spec_from_file_location("bench_graph", ROOT / "scripts" / "bench-graph.py")
bench_graph = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench_graph)
ms = bench_graph.ms


def lines(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def decode_rows(folder):
    return [{"file": r["file"], "pixels": f'{r["width"]}x{r["height"]}', "mpx": r["width"] * r["height"] / 1e6,
             "tiles": TILES[r["file"]], "ms": r["ms"]} for r in lines(folder / "fixtures.jsonl")]


def versions():
    pins = re.findall(r'^(\S+) = (?:\{ version = )?"=([^"]+)"', (ROOT / "bench" / "native" / "Cargo.toml").read_text(), re.M)
    return dict(pins)


def machine(folder):
    cpu, threads, rustc, system = (folder / "machine.txt").read_text().splitlines()[:4]
    return {"cpu": cpu, "threads": int(threads), "rustc": rustc.split()[1], "os": system}


def ride(folder):
    rows = lines(folder / "ride.jsonl")
    return {"file": f"mountain bike clip, median of {len(rows)}", "pixels": "1280x720", "mpx": 0.9216,
            "ms": {k: round(statistics.median(r["ms"][k] for r in rows), 4) for k in rows[0]["ms"]}}


def imported(measured, run):
    x86, arm = measured / f"measured-{X86}", measured / f"measured-{ARM}"
    now = {(r["group"], r["case"]): r["ns"] / 1e6 for r in lines(x86 / "criterion-now.jsonl")}
    first = {r["case"]: r["ns"] / 1e6 for r in lines(x86 / "criterion-first.jsonl")}
    group = lambda name: {case: round(v, 7) for (g, case), v in now.items() if g == name}
    shutil.copyfile(measured / "measured-browser" / "results.jsonl", ROOT / "bench" / "browser" / "results.jsonl")
    decode = decode_rows(x86)
    return {
        "_comment": "Every native number the README and docs/BENCHMARKS.md show, from one run of the Measure "
                    "workflow (.github/workflows/measure.yml), written by scripts/bench-tables.py --import.",
        "run": f"https://github.com/tbraun96/heic-rs/actions/runs/{run}",
        "machine": machine(x86), "machine_arm64": machine(arm),
        "versions": versions(),
        "method": "Whole file in, RGB8 out. One warm-up discarded, best of nine, decoders run alternately, "
                  "the cycle repeated ten times, lowest reported.",
        "decode": decode, "decode_arm64": decode_rows(arm),
        "ride": ride(x86), "ride_arm64": ride(arm),
        "parallel": [{"file": r["file"], "tiles": r["tiles"], "serial_ms": r["ms"][ONE], "pooled_ms": r["ms"]["heic-rs"]}
                     for r in decode],
        "color": [{"case": f"{size} 4:2:0 {layout}", "before_ms": first[f"{size} {layout}"],
                   "after_ms": now["color_convert", f"{size} 4:2:0 8bit {layout}"]}
                  for size in ("512x512", "2048x1536") for layout in ("Rgb8", "Rgba8", "Rgb16")],
        "color_all": group("color_convert"), "color_threads": group("color_threads"),
        "container_parse": group("container_parse"), "grid_compose": group("grid_compose"),
    }


def decode_table(rows, versions):
    names = ["heic-rs", *versions]
    out = [f'| file | pixels | `heic-rs` | {" | ".join(f"`{n}` {v}" for n, v in versions.items())} | `heic-rs`, one thread |',
           "|---|---|" + "---:|" * (len(names) + 1)]
    for r in rows:
        fastest = min(r["ms"][n] for n in names)
        times = [f"**{ms(r['ms'][n])}**" if r["ms"][n] == fastest else ms(r["ms"][n]) for n in names]
        out.append(f'| {r["file"]} | {r["pixels"]} | {" | ".join(times)} | {ms(r["ms"][ONE])} |')
    return "\n".join(out)


def parallel_table(d):
    out = ["| file | serial | pooled | speed-up | tiles |", "|---|---:|---:|---:|---:|"]
    for r in d["parallel"]:
        out.append(f'| `{r["file"]}` | {ms(r["serial_ms"])} | {ms(r["pooled_ms"])} | {r["serial_ms"] / r["pooled_ms"]:.1f}x | {r["tiles"]} |')
    return "\n".join(out)


def threads_table(d):
    out = ["| size | serial | pooled | speed-up | pooled in a decode? |", "|---|---:|---:|---:|---|"]
    for size in ("512x512", "1024x1024", "2048x1536", "4032x3024"):
        serial, pool = (d["color_threads"][f"{size} {tag}"] for tag in ("serial", "pool"))
        out.append(f'| {size} | {ms(serial)} | {ms(pool)} | {serial / pool:.1f}x | {"**no**: below the floor" if size == "512x512" else "yes"} |')
    return "\n".join(out)


def container_table(d):
    micro = lambda v: f"{v * 1e6:.0f} ns" if v < 0.001 else f"{v * 1e3:.2f} us" if v < 0.1 else ms(v)
    out = ["| group | case | median |", "|---|---|---:|"]
    out += [f'| `container_parse` | `{k}` ({v}) | {micro(d["container_parse"][k])} |' for k, v in CONTAINER.items()]
    out += [f'| `grid_compose` | {v} | {micro(d["grid_compose"][k])} |' for k, v in COMPOSED.items()]
    return "\n".join(out)


def color_table(d):
    before = {r["case"]: r["before_ms"] for r in d["color"]}
    out = ["| case | before | after | after, Mpx/s |", "|---|---:|---:|---:|"]
    for size in ("512x512", "2048x1536"):
        w, h = map(int, size.split("x"))
        for case in COLOR:
            after = d["color_all"].get(f"{size} {case}")
            if after is not None:
                old = before.get(f"{size} {case.replace('8bit ', '')}") if "8bit" in case else None
                out.append(f'| {size} {case.replace("bit", "-bit")} | {ms(old) if old else "-"} | **{ms(after)}** | {w * h / after / 1000:.0f} |')
    return "\n".join(out)


def machine_line(d):
    say = lambda m: f'{m["cpu"]}, {m["threads"]} threads, {m["os"]}, rustc {m["rustc"]}'
    return (f'**Machines.** GitHub\'s runners, in [one run]({d["run"]}) of the Measure workflow: x86-64 ({say(d["machine"])}), '
            f'and arm64 ({say(d["machine_arm64"])}).')


def blocks(d):
    return {"bench-machine": machine_line(d),
            "bench-decode": f'x86-64:\n\n{decode_table([*d["decode"], d["ride"]], d["versions"])}\n\narm64:\n\n{decode_table([*d["decode_arm64"], d["ride_arm64"]], d["versions"])}',
            "bench-parallel": parallel_table(d), "bench-threads": threads_table(d), "bench-container": container_table(d),
            "bench-color": color_table(d)}


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    if mode == "--import" and len(sys.argv) == 4:
        DATA.write_text(json.dumps(imported(pathlib.Path(sys.argv[2]), sys.argv[3]), indent=2, ensure_ascii=False) + "\n")
        return
    if mode not in ("--write", "--check"):
        sys.exit(__doc__)
    text = PAGE.read_text()
    new = text
    for name, block in blocks(json.loads(DATA.read_text())).items():
        new, found = re.subn(rf"(<!-- {name}:start -->\n).*?(<!-- {name}:end -->)",
                             lambda m, b=block: f"{m[1]}{b}\n{m[2]}", new, flags=re.S)
        if found != 1:
            sys.exit(f"docs/BENCHMARKS.md: {found} blocks {name}")
    if mode == "--write":
        PAGE.write_text(new)
    elif new != text:
        sys.exit("STALE: docs/BENCHMARKS.md disagrees with benches/results.json; run python3 scripts/bench-tables.py --write")
    print("docs/BENCHMARKS.md agrees with benches/results.json")


if __name__ == "__main__":
    main()
