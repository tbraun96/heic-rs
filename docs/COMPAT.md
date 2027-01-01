# heic-rs compatibility

What heic-rs reads and writes, which Rust versions and targets it builds on, and the suites that
check it. The "Apple decoder reference suite passing" badge in the README refers to the
[reference-decode suite](#the-reference-decode-suite) below: every fixture with a reference image is
decoded by heic-rs and compared with Apple's own decode of the same file, in `cargo test` on every
CI run.

## Rust versions and targets

- Minimum supported Rust version: 1.85 (`rust-version` in `Cargo.toml`), edition 2024.
- CI runs `cargo test --all-features` and `cargo test --no-default-features` on stable and on 1.85,
  on Linux, macOS and Windows.
- `wasm32-unknown-unknown` is checked on every push with `--no-default-features`; the `wasm/`
  wrapper is what [heic-rs.avarok.net](https://heic-rs.avarok.net) runs.
- Default features: `std` (the `io` module) and `parallel` (a `rayon` pool). With default features
  off the crate has zero dependencies. See [DESIGN.md](DESIGN.md#features).

## The reference-decode suite

`heic-rs` measures its correctness against the **platform decoder**, not against another Rust crate.

Fixtures are encoded with macOS `sips -s format heic`, and the ground truth is whatever Apple's own
HEIC decoder produces for them:

```
sips -s format png <file>.heic --out <file>.ref.png
```

The pixel tests compare our output against those reference PNGs. Where a fixture's chroma is
constant — an achromatic checkerboard, a solid colour — there is nothing for a chroma upsampler to
disagree about and the comparison is asserted **bit exact**; the 1024x1024 checkerboard, which is
also a 2x2 grid, matches Apple's decode sample for sample. Everywhere else the floor is stated twice,
on RGB and on BT.601 luma, because luma is the half that no upsampling choice can move:

| fixture | shape | measured | asserted |
|---|---|---|---|
| `flat-white-16.heic` | 16x16 solid | exact | exact |
| `checker-64.heic` | 64x64 achromatic | exact | exact |
| `checker-1024.heic` | 2x2 grid, achromatic | exact | exact |
| `flat-64.heic` | 64x64 solid grey | 49.8 dB RGB / 59.0 dB luma | >= 45 / >= 55 dB |
| `rgb-strips-96.heic` | saturated bars | 49.1 dB RGB / 57.6 dB luma | >= 45 / >= 55 dB |
| `gradient-512.heic` | single tile, smooth | 47.8 dB RGB / 60.0 dB luma | >= 45 / >= 55 dB |
| `photo-2048.heic` | 4x3 grid, smooth synthetic | 48.2 dB RGB / 59.9 dB luma | >= 45 / >= 55 dB |
| `rotated-90.heic` | the same, with an `irot` | 48.2 dB RGB / 60.0 dB luma | >= 45 / >= 55 dB |
| `with-exif.heic` | the same, with an EXIF item | 48.2 dB RGB / 59.9 dB luma | >= 45 / >= 55 dB |

The floors sit three to five decibels under what is measured, which is the width of a rounding-tie
disagreement. A wrong coefficient, a wrong prediction mode or a mis-sited chroma plane costs tens of
decibels, not three, so these thresholds catch a regression rather than merely recording one.

`rotated-90.heic` is compared against the platform decoder's *rotated* output, so it fails if `irot`
is skipped or applied out of order rather than only if it is applied wrongly. That is every fixture
in the corpus; none is left out of the gate.

`tests/pixels_grids.rs` holds two more grids to the same reference, Apple's decode:
`grid-422-10bit.heic` (4:2:2, 10-bit) and `full-range-no-colr.heic`, written by libheif's `heif-enc`
in layouts `sips` cannot write ([tests/fixtures/README.md](../tests/fixtures/README.md)).

Comparing against the OS decoder is deliberate. Differential-testing against another implementation
means inheriting that implementation's bugs as "expected" output. The platform decoder is independent
of that problem.

## The encoder round-trip suite

The encoder's correctness is a property, not a tolerance: in lossless mode the decoded pixels equal
the input. `tests/encode_roundtrip.rs` reads PNGs with the `png` crate — a 1×1 pixel, 17×13, a
gradient, noise, RGBA with varying and with opaque alpha, grey, a 530×520 grid, and the synthetic
photo, gradient and checkerboard above — encodes each, decodes it with `heic-rs`, and requires the
bytes to be equal. A second CI job decodes every one of those files with libheif's `heif-dec`, which
shares no code with this crate, and requires the same. The `encode` fuzz target checks the same
property on arbitrary images. In the other direction, `tests/lossless_conformance.rs` decodes
lossless files written by x265 and requires the source's bytes.

## Supported and not supported

Supported:

- HEIC/HEIF brands: `heic`, `heix`, `heim`, `heis`, `hevc`, `mif1`, `msf1`.
- Single-item images and grid-derived images (`grid`), including tile compositing.
- Transform properties: `irot` (rotation), `imir` (mirror), `clap` (clean aperture).
- EXIF and ICC profile extraction.
- 8-bit and 10-bit samples; 4:2:0, 4:2:2, 4:4:4, and monochrome chroma formats.
- Lossless pictures (`cu_transquant_bypass_flag`) and the identity matrix (`matrix_coefficients` 0).
- Encoding 8-bit RGB, RGBA, BGR, BGRA and grey: lossless (bit-exact, HEVC 4:4:4) or lossy (HEVC
  Main 4:2:0), with alpha and grids.

Grid support is not optional for reading real files. macOS `sips` begins tiling above 512 px on a
side, so anything larger is stored as a `grid` derivation of 512x512 tiles: a 1024x1024 image becomes
2x2, and 2048x1536 becomes 4x3. The common iPhone shape, 4032x3024, arrives as 8 columns by 6 rows.
A decoder that handles only single-item images will fail on most photographs an iPhone or a Mac
actually produces.

Not supported, and reported as `Error::Unsupported` with a message naming the reason:

- AVIF. The error message names AVIF explicitly; it is a different codec in the same container
  family, and this crate does not decode it.
- Image sequences and animation.
- `iovl` overlay derivation.
- Encoding 16-bit samples, lossy 4:4:4, and image sequences.
- Inter prediction, P and B slices, and multi-picture sequences: this decodes still pictures.
- The multilayer, 3D and screen-content extensions; and the range-extension tools RDPCM,
  cross-component prediction, extended precision and CABAC bypass alignment.

## Alternatives

| Crate | Language | Licence | unsafe in the crate | C toolchain needed |
|---|---|---|---|---|
| `heic-rs` | Rust | MIT OR Apache-2.0 | none (`#![forbid(unsafe_code)]`) | no |
| `heifer`, `heif-oxide`, `heic-decoder` | Rust | MIT OR Apache-2.0 | none | no |
| `heic` (imazen) | Rust | AGPL-3.0, or commercial | none | no |
| `libheif-rs` | Rust bindings to C `libheif` | LGPL-3.0 for the library, and in practice GPL-encumbered codec plugins | yes, FFI throughout | yes |

Notes on that table:

- `libheif-rs` wraps the C library `libheif`. The library itself is LGPL-3.0, and the HEVC codec
  plugins usually shipped alongside it (`libde265`, `x265`) carry their own stronger terms, so in
  practice a deployment built this way is GPL-encumbered. You also inherit a C build dependency.
- Browsers: as of writing, Safari decodes HEIC in `<img>` and `createImageBitmap`, while Chrome and
  Firefox do not. Browser support moves; check current data before relying on either answer.

Which of the pure-Rust ones is fastest depends on the processor and the picture; they are measured side
by side in [BENCHMARKS.md](BENCHMARKS.md#against-the-other-pure-rust-decoders). `heifer` also reads files
that `heic-rs` refuses, such as those with the range-extension tools listed above, and AVIF.
