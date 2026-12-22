#!/usr/bin/env python3
"""Exit 0 when two 8-bit PNGs hold the same pixels, 1 otherwise.

Pure stdlib, so that CI's independent-decoder check depends on neither
heic-rs nor the `png` crate. Both images are widened to RGBA before the
comparison (grey g becomes g,g,g; a missing alpha is 255), because a decoder
may write a grey or opaque image with more channels than its source had.

Usage: python3 scripts/same-pixels.py a.png b.png
"""

import struct
import sys
import zlib

CHANNELS = {0: 1, 2: 3, 4: 2, 6: 4}


def read(path):
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG")
    at, idat = 8, b""
    while at < len(data):
        length, tag = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + length]
        if tag == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            if depth != 8 or interlace != 0 or colour not in CHANNELS:
                raise ValueError(f"{path}: only 8-bit, non-interlaced grey/RGB/RGBA")
        elif tag == b"IDAT":
            idat += body
        at += 12 + length
    n = CHANNELS[colour]
    stride = width * n
    raw = zlib.decompress(idat)
    rows, prev = [], bytearray(stride)
    for y in range(height):
        kind = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            a = line[x - n] if x >= n else 0
            b = prev[x]
            c = prev[x - n] if x >= n else 0
            if kind == 1:
                line[x] = (line[x] + a) & 255
            elif kind == 2:
                line[x] = (line[x] + b) & 255
            elif kind == 3:
                line[x] = (line[x] + (a + b) // 2) & 255
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
            elif kind != 0:
                raise ValueError(f"{path}: filter {kind}")
        rows.append(bytes(line))
        prev = line
    rgba = bytearray()
    for line in rows:
        for x in range(width):
            p = line[x * n:(x + 1) * n]
            if n == 1:
                rgba += bytes((p[0], p[0], p[0], 255))
            elif n == 2:
                rgba += bytes((p[0], p[0], p[0], p[1]))
            elif n == 3:
                rgba += p + b"\xff"
            else:
                rgba += p
    return width, height, bytes(rgba)


def main():
    a, b = read(sys.argv[1]), read(sys.argv[2])
    if a[:2] != b[:2]:
        print(f"size differs: {a[:2]} vs {b[:2]}")
        sys.exit(1)
    differ = sum(1 for i in range(0, len(a[2]), 4) if a[2][i:i + 4] != b[2][i:i + 4])
    if differ:
        print(f"{differ} of {a[0] * a[1]} pixels differ")
        sys.exit(1)
    print(f"identical ({a[0]}x{a[1]})")


if __name__ == "__main__":
    main()
