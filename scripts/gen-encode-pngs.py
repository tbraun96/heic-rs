#!/usr/bin/env python3
"""Generate the PNGs the encoder round-trip tests start from.

Pure stdlib. Every pixel is synthesised here, so the fixtures carry no
third-party image data. Each image is chosen for a path through the encoder:
odd and tiny sizes, grey, alpha (varying and opaque), noise that defeats
prediction, and a size that becomes a grid of 512x512 tiles.

Usage: python3 scripts/gen-encode-pngs.py tests/fixtures/encode
"""

import os
import random
import struct
import sys
import zlib

CHANNELS = {0: 1, 2: 3, 6: 4}  # PNG colour type -> samples per pixel


def _chunk(tag: bytes, payload: bytes) -> bytes:
    crc = zlib.crc32(tag + payload) & 0xFFFFFFFF
    return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", crc)


def write_png(path: str, width: int, height: int, colour_type: int, pixel) -> None:
    """Write an 8-bit PNG; `pixel(x, y)` returns a tuple of samples."""
    n = CHANNELS[colour_type]
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        for x in range(width):
            p = pixel(x, y)
            if len(p) != n:
                raise ValueError(f"{path}: pixel has {len(p)} samples, want {n}")
            raw += bytes(p)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, colour_type, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(_chunk(b"IHDR", ihdr))
        f.write(_chunk(b"IDAT", zlib.compress(bytes(raw), 9)))
        f.write(_chunk(b"IEND", b""))


def main() -> None:
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    rng = random.Random(20261222)
    noise = {}

    def n(x, y, k):
        key = (x, y, k)
        if key not in noise:
            noise[key] = rng.randrange(256)
        return noise[key]

    images = [
        ("one-1x1.png", 1, 1, 2, lambda x, y: (200, 17, 99)),
        ("odd-17x13.png", 17, 13, 2, lambda x, y: (x * 15, y * 19, (x * y * 7) & 255)),
        ("gradient-64x48.png", 64, 48, 2, lambda x, y: (x * 4, y * 5, 255 - x * 2 - y * 2)),
        ("noise-40x40.png", 40, 40, 2, lambda x, y: (n(x, y, 0), n(x, y, 1), n(x, y, 2))),
        (
            "alpha-33x21.png", 33, 21, 6,
            lambda x, y: ((x * 7) & 255, (y * 12) & 255, 128, (x * 8 + y * 3) & 255),
        ),
        ("opaque-alpha-24x24.png", 24, 24, 6, lambda x, y: (x * 10, 255 - y * 10, 60, 255)),
        ("grey-31x9.png", 31, 9, 0, lambda x, y: ((x * 8 + y * 29) & 255,)),
        (
            "grid-530x520.png", 530, 520, 2,
            lambda x, y: (x * 255 // 529, y * 255 // 519, ((x // 16 + y // 16) & 1) * 255),
        ),
    ]
    for name, w, h, ct, px in images:
        write_png(os.path.join(out, name), w, h, ct, px)
        print(f"wrote {name} ({w}x{h}, colour type {ct})")


if __name__ == "__main__":
    main()
