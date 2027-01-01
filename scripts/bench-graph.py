#!/usr/bin/env python3
"""Draw the README's performance charts from benches/results.json.

Every native number the README and docs/BENCHMARKS.md show lives in that one file. This script renders
it as SVG, once for a light ground and once for a dark one, because GitHub serves whichever the
reader's theme asks for. scripts/bench-tables.py writes and checks the tables from the same file.

    python3 scripts/bench-graph.py --write
"""

import argparse
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "benches" / "results.json"
OUT = ROOT / "assets"

# Neutral inks, with heic-rs's accent (refresh.toml [accent], assets/mark.svg) as "ours".
THEMES = {
    "light": dict(bg="#FFFFFF", edge="#E9E6F0", ink="#17141F", muted="#6E6880",
                  ours="#1F7A2C", theirs="#CFCAD9", track="#F5F3F9", gold="#EFB338"),
    "dark": dict(bg="#0F0D14", edge="#272231", ink="#F4F2F9", muted="#9A94AE",
                 ours="#5FDC6B", theirs="#3B3549", track="#17141F", gold="#EFB338"),
}
FONT = "ui-monospace, SFMono-Regular, 'IBM Plex Mono', Menlo, monospace"
SANS = "'IBM Plex Sans', -apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, sans-serif"

W, LEFT, BAR_X, BAR_W, ROW_H, HEAD = 900, 24, 250, 470, 76, 96


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def px(m):
    return f"{m:.2f} Mpx" if m >= 1 else f"{m*1000:.0f} kpx"


def ms(v):
    return f"{v:.3f} ms" if v < 1 else f"{v:.2f} ms"


def chart(title, note, rows, legend, t, label_key="label"):
    """rows: [{label, sub, a, b, badge, badge_good}] where `a` is ours and `b` the comparison."""
    c = THEMES[t]
    h = HEAD + ROW_H * len(rows) + 20
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{h}" '
         f'viewBox="0 0 {W} {h}" role="img" aria-label="{esc(title)}">',
         f'<rect x="0.5" y="0.5" width="{W-1}" height="{h-1}" rx="14" fill="{c["bg"]}" '
         f'stroke="{c["edge"]}"/>',
         f'<text x="{LEFT}" y="40" font-family="{SANS}" font-size="19" font-weight="600" '
         f'fill="{c["ink"]}">{esc(title)}</text>',
         f'<text x="{LEFT}" y="63" font-family="{SANS}" font-size="13" fill="{c["muted"]}">'
         f'{esc(note)}</text>']
    # legend
    lx = W - LEFT
    for name, col in reversed(legend):
        o.append(f'<text x="{lx}" y="41" font-family="{SANS}" font-size="12.5" '
                 f'fill="{c["muted"]}" text-anchor="end">{esc(name)}</text>')
        lx -= 8 + 7 * len(name)
        o.append(f'<rect x="{lx-11}" y="32" width="11" height="11" rx="3" fill="{c[col]}"/>')
        lx -= 24
    for i, r in enumerate(rows):
        y = HEAD + i * ROW_H
        peak = max(r["a"], r["b"]) or 1
        o.append(f'<text x="{LEFT}" y="{y+20}" font-family="{FONT}" font-size="13.5" '
                 f'font-weight="500" fill="{c["ink"]}">{esc(r[label_key])}</text>')
        o.append(f'<text x="{LEFT}" y="{y+38}" font-family="{SANS}" font-size="12" '
                 f'fill="{c["muted"]}">{esc(r["sub"])}</text>')
        for j, (val, col) in enumerate(((r["a"], "ours"), (r["b"], "theirs"))):
            by = y + 2 + j * 26
            o.append(f'<rect x="{BAR_X}" y="{by}" width="{BAR_W}" height="20" rx="5" '
                     f'fill="{c["track"]}"/>')
            w = max(3, round(BAR_W * val / peak))
            o.append(f'<rect x="{BAR_X}" y="{by}" width="{w}" height="20" rx="5" fill="{c[col]}"/>')
            inside = c["bg"] if col == "ours" else c["ink"]
            tx, anchor, fill = (BAR_X + w - 9, "end", inside) if w > 96 else (
                BAR_X + w + 9, "start", c["muted"])
            o.append(f'<text x="{tx}" y="{by+14}" font-family="{FONT}" font-size="12.5" '
                     f'font-weight="600" fill="{fill}" text-anchor="{anchor}">{ms(val)}</text>')
        good = r["badge_good"]
        col = c["ours"] if good else c["gold"]
        o.append(f'<text x="{W-LEFT}" y="{y+30}" font-family="{FONT}" font-size="17" '
                 f'font-weight="700" fill="{col}" text-anchor="end">{esc(r["badge"])}</text>')
    o.append("</svg>")
    return "\n".join(o) + "\n"


def decode_rows(rows):
    """heic-rs beside whichever other decoder is fastest on that file."""
    out = []
    for r in rows:
        ours = r["ms"]["heic-rs"]
        name, best = min(((n, v) for n, v in r["ms"].items() if not n.startswith("heic-rs")), key=lambda p: p[1])
        out.append(dict(label=r["file"].split(",")[0], sub=f'{r["pixels"]}  ·  against {name}', a=ours, b=best,
                        badge=f"{best / ours:.2f}× faster" if best >= ours else f"{ours / best:.2f}× slower", badge_good=best >= ours))
    return out


def build(d, t):
    legend = [("heic-rs", "ours"), ("fastest other", "theirs")]
    x86, arm64 = [*d["decode"], d["ride"]], [*d["decode_arm64"], d["ride_arm64"]]
    col = [dict(label=r["case"], sub="fused upsample + fixed-point matrix",
                a=r["after_ms"], b=r["before_ms"],
                badge=f'{r["before_ms"]/r["after_ms"]:.1f}×', badge_good=True)
           for r in d["color"]]
    return {
        "bench-decode": chart("Decode on x86-64: whole file in, RGB8 out", d["method"], decode_rows(x86), legend, t),
        "bench-decode-arm64": chart("Decode on arm64: whole file in, RGB8 out", d["method"], decode_rows(arm64), legend, t),
        "bench-color": chart("Colour conversion, one thread", "YUV 4:2:0 to interleaved RGB, "
                             "before and after the fused fixed-point rewrite.", col,
                             [("after", "ours"), ("before", "theirs")], t),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true", help="write assets/*.svg")
    a = ap.parse_args()
    d = json.loads(DATA.read_text())
    n = 0
    for t in ("light", "dark"):
        for name, svg in build(d, t).items():
            p = OUT / (f"{name}.svg" if t == "light" else f"{name}-dark.svg")
            if a.write:
                p.write_text(svg)
                n += 1
            print(("wrote " if a.write else "would write ") + str(p.relative_to(ROOT)))
    return n


if __name__ == "__main__":
    main()
