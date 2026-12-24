#!/usr/bin/env python3
"""Write heic-rs's mark: assets/mark.svg (light backgrounds) and assets/mark-ondark.svg.

The mark is a photograph stored the way HEIC stores one: a 2x2 grid of tiles, with a mountain
cut out across the lower pair and a sun in the project's accent. Same geometry in both files;
only the ink and the accent change.

    python3 scripts/gen-mark.py
"""

import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
VARIANTS = {"mark.svg": ("#1F1A2E", "#1F7A2C"), "mark-ondark.svg": ("#F4F2F9", "#5FDC6B")}
MOUNTAIN = "M0 64 L0 56 L21 35 L31 45 L44 30 L64 54 L64 64 Z"


def mark(ink, accent):
    tiles = "".join(f'<rect x="{x}" y="{y}" width="27" height="27" rx="5"/>' for y in (4, 33) for x in (4, 33))
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64" role="img" aria-label="heic-rs mark">
  <title>heic-rs</title>
  <defs>
    <mask id="cut">
      <rect width="64" height="64" fill="#fff"/>
      <path d="{MOUNTAIN}" fill="#000"/>
    </mask>
  </defs>
  <g fill="{ink}" mask="url(#cut)">{tiles}</g>
  <circle cx="46.5" cy="17.5" r="6.5" fill="{accent}"/>
</svg>
'''


if __name__ == "__main__":
    for name, (ink, accent) in VARIANTS.items():
        (ROOT / "assets" / name).write_text(mark(ink, accent))
        print(f"wrote assets/{name}")
