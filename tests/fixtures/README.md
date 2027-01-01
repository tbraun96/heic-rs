# heic-rs test fixtures

**Everything in this directory is generated.** `scripts/make-fixtures.sh` builds it
from PNGs synthesised by `scripts/gen-pngs.py`, a pure-stdlib Python 3 script that
writes every pixel itself (`zlib`, `struct`, `sys`, `os` only -- no PIL, no numpy).
**No third-party image data is included**, nothing is downloaded, and no fixture was
hand-edited.

The fixtures are licensed **MIT OR Apache-2.0**, the same as the crate.

## Regenerating

```sh
bash scripts/make-fixtures.sh
```

Re-running is safe: every output is rewritten from scratch. macOS only -- it needs
Apple's `sips`, which is what encodes the HEIC and produces the reference decode.

## How each fixture is made

1. `scripts/gen-pngs.py` writes a source PNG (8-bit RGB, colour type 2, non-interlaced)
   into a temp directory.
2. `sips -s format heic <png> --out <name>.heic` encodes it.
3. `sips -s format png <name>.heic --out <name>.ref.png` decodes that HEIC back.

Step 3 matters: `<name>.ref.png` is **Apple's decode of our HEIC**, not the original
source PNG. It is the ground truth to compare `heic-rs` output against. HEVC is lossy
and the pipeline is 4:2:0, so expect a few code values of drift -- see
`GROUND-TRUTH.md` for measured spot values and a suggested tolerance.

`GROUND-TRUTH.md` holds the parsed ISOBMFF box structure of every `.heic`: brands,
primary item, item list, grid geometry, property values, and `iloc` layout. Use it
to write exact parser assertions.

## The fixtures

| File | Dimensions | What it depicts | Structure |
|---|---|---|---|
| `flat-white-16.heic` | 16x16 | Solid white (255,255,255) | single `hvc1` item |
| `flat-64.heic` | 64x64 | Solid RGB (200,30,60) | single `hvc1` item |
| `checker-64.heic` | 64x64 | 8px black/white checkerboard, top-left cell white | single `hvc1` item |
| `rgb-strips-96.heic` | 96x32 | Three 32px vertical strips: pure red, pure green, pure blue | single `hvc1` item |
| `gradient-512.heic` | 512x512 | Red ramps left to right, green ramps top to bottom, blue constant 128 | single `hvc1` item |
| `checker-1024.heic` | 1024x1024 | 64px black/white checkerboard, top-left cell white | `grid`, 2 rows x 2 cols of 512x512 tiles |
| `photo-2048.heic` | 2048x1536 | Smooth synthetic multi-colour field built from superposed sinusoids | `grid`, 3 rows x 4 cols of 512x512 tiles |
| `rotated-90.heic` | 1536x2048 | `photo-2048` put through `sips -r 90` | `grid`, 4 rows x 3 cols; rotation is baked into the pixels, `irot` is still 0 |
| `with-exif.heic` | 2048x1536 | `photo-2048` with description, copyright and artist set via `sips -s` | `grid`, 3 rows x 4 cols, plus an `Exif` item and an XMP `mime` item |
| `three-images.heic` | 64x48, 64x48, 32x80 | Three images: solid (220,30,30), solid (30,200,40), and (40,60,230) at half alpha | three `hvc1` images with a thumbnail each, the third with an alpha item; made by libheif's `heif-enc -t 16` from three flat PNGs, as `sips` writes one image per file; no `.ref.png` |

Each `.heic` has a matching `.ref.png` at the same dimensions (8-bit RGB, colour
type 2).

### `grid-422-10bit.heic`, `full-range-no-colr.heic`

Two grids in layouts `sips` cannot write, from `scripts/make-grid-vectors.sh` (macOS, needs
libheif's `heif-enc` with x265; the source PNGs come from the pure-stdlib
`scripts/gen-grid-pngs.py`). Their `.ref.png` is Apple's decode, as for the files above, but
16-bit RGB.

| File | Dimensions | What it depicts | Structure |
|---|---|---|---|
| `grid-422-10bit.heic` | 192x128 | Slow colour waves | `grid`, 2 rows x 3 cols of 64x64 tiles, 4:2:2 10-bit (RExt), nclx full range: the layout of Canon and Sony `.HIF` files |
| `full-range-no-colr.heic` | 128x128 | Near black (8) and near white (248) on top; a grey ramp and a colour ramp below | `grid`, 2 x 2 of 64x64 tiles, 4:2:0 10-bit, **no `colr`**: full range is said only in the tiles' VUI, as some phones write it (the `nclx` box heif-enc writes is renamed `free`) |

Expect a few code values of drift, and more on the seams between tiles, where Apple upsamples
each tile's chroma on its own.

### `hevc/intra-422-10.hevc`

A raw HEVC stream (Annex B), not a HEIC: one 128x128 intra picture of FFmpeg's
synthetic `testsrc2` pattern, 4:2:2 10-bit in the RExt profile, encoded by x265.
`sips` cannot write 4:2:2, which is what Canon and Sony cameras put in their `.HIF`
files, so this one vector comes from `scripts/make-422-vector.sh` instead (Linux or
macOS, needs FFmpeg with libx265). Its ground truth is FFmpeg's own decode, kept as
a checksum in `src/hevc/golden_422.rs`, which the decoder must match sample for sample.

### `hevc/intra-444-8.hevc`

`sips` only writes 4:2:0, so `hevc/intra-444-8.hevc` is made by
`scripts/make-444-vector.sh` instead: one 128x128 intra picture of FFmpeg's own
`testsrc2` pattern, encoded by x265 in 4:4:4 8-bit. Its ground truth is FFmpeg's
decode, as a checksum in `src/hevc/golden_444.rs`. It needs ffmpeg with libx265.

### `hevc/clauses/*.hevc`

Thirteen raw HEVC streams of 99 to 1196 bytes, one for each clause that
`src/hevc/golden_clauses.rs` names. They are valid, but no common encoder writes them: a
generator chose their syntax elements at random, and the smallest stream that shows each
clause was kept. Their ground truth is the decode of HM 18.0, the reference software of the
standard; `scripts/clause-vectors.py` prints the checksums from it.

## Caveats for test authors

* `irot` is present in **every** fixture with **angle 0**. Presence alone does not
  mean the image is rotated.
* `sips -r 90` re-encodes pixels instead of writing `irot`, so `rotated-90.heic`
  exercises a transposed grid, not orientation metadata. No fixture here has a
  non-zero `irot` or any `imir`.
* `sips -r 90` also injects an `Exif` item as a side effect, so `rotated-90.heic`
  has one too -- it is not a metadata-free file.
* No fixture has alpha; `auxC` appears nowhere.
* These bytes come from the host's HEVC encoder. A different macOS release may
  produce different offsets, lengths and level_idc values -- regenerate
  `GROUND-TRUTH.md` alongside the fixtures if you re-run the script on a new OS.

## `encode/`: sources for the encoder

`encode/*.png` are the inputs of `tests/encode_roundtrip.rs`, written by
`python3 scripts/gen-encode-pngs.py tests/fixtures/encode` (pure stdlib, every pixel
synthesised): a 1x1 pixel, 17x13, a gradient, noise, RGBA with varying and with opaque
alpha, grey, and 530x520, which becomes a grid of tiles. The test encodes each losslessly
and requires the decode to equal the PNG's bytes, as read by the `png` crate.

`encode/x265-lossless-444*.heic` come from another encoder, for the decoder: libheif 1.23.7's
`heif-enc` with x265 4.4,

```sh
heif-enc -L -p chroma=444 --matrix_coefficients=0 --full_range_flag=1 -o <out>.heic <src>.png
```

from `gradient-64x48.png`, `odd-17x13.png` and `alpha-33x21.png`. They are lossless
4:4:4 with `cu_transquant_bypass_flag` and the identity matrix, and
`tests/lossless_conformance.rs` requires heic-rs to decode each to its source exactly.
