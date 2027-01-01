#!/usr/bin/env python3
"""Print the checksums of src/hevc/golden_clauses.rs from the reference software.

    python3 scripts/clause-vectors.py <TAppDecoder>

<TAppDecoder> is the decoder of HM 18.0 (https://vcgit.hhi.fraunhofer.de/jvet/HM), the
reference software of H.265 (Rec. ITU-T H.265.2), built with -DHIGH_BITDEPTH=ON. It is only
run. The checksum is FNV-1a over the samples of Y, Cb and Cr, two bytes each.
"""

import pathlib
import subprocess
import sys
import tempfile

VECTORS = pathlib.Path(__file__).parent.parent / "tests/fixtures/hevc/clauses"
# The reference software writes the samples of the others as single bytes.
TWELVE_BITS = {"dependent-slices", "wpp-tiles"}


def fnv1a(data: bytes) -> int:
    total = 0xCBF29CE484222325
    for byte in data:
        total = (total ^ byte) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return total


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for stream in sorted(VECTORS.glob("*.hevc")):
        with tempfile.TemporaryDirectory() as folder:
            out = pathlib.Path(folder) / "out.yuv"
            subprocess.run(
                [sys.argv[1], "-b", stream, "-o", out, "-d", "0"],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            data = out.read_bytes()
        if stream.stem not in TWELVE_BITS:
            data = bytes(b for v in data for b in (v, 0))
        print(f"{stream.stem:28} {fnv1a(data):#018x}")


if __name__ == "__main__":
    main()
