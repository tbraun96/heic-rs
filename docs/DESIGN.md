# heic-rs design

heic-rs is a pure-Rust HEIC/HEIF decoder and encoder: the ISOBMFF container, the HEVC
still-picture bitstream, grid derivation, transforms and colour conversion are all implemented in
this crate, with no C code and no `unsafe`. This page covers what it implements, the rules every
module follows, the public API and where the work is going. The measurements are in
[BENCHMARKS.md](BENCHMARKS.md); what it reads and writes, and how that is verified, is in
[COMPAT.md](COMPAT.md).

## What is implemented

The crate decodes HEIC files to pixels, end to end, with no C and no `unsafe` anywhere in the
chain:

- ISOBMFF box parsing, `ftyp` brand handling.
- `meta` and its children: `hdlr`, `pitm`, `iinf`/`infe`, `iref`, `iprp`/`ipco`/`ipma`, `iloc`, `idat`.
- Item properties: `hvcC`, `ispe`, `pixi`, `colr`, `irot`, `imir`, `clap`, `auxC`, `pasp`.
- Grid (`grid`) derivation, tile compositing, and rotation/mirror transforms.
- EXIF and ICC profile extraction.
- YUV to RGB colour conversion (BT.601, BT.709, BT.2020; full and limited range) with chroma upsampling.
- The HEVC still-picture intra decoder: NAL and parameter set parsing, CABAC, the coding quadtree,
  intra prediction, the inverse transforms, dequantisation, deblocking and SAO. Main, Main 10 and
  Main Still Picture; 4:2:0, 4:2:2, 4:4:4 and monochrome; 8-bit and 10-bit.
- Lossless coding (`cu_transquant_bypass_flag`) and the identity matrix, from the range extensions.
- Tile and colour parallelism behind the default-on `parallel` feature.
- **Encoding**, since 0.2.0: 8-bit RGB, RGBA, BGR, BGRA or grey pixels to a HEIC file. Lossless is
  HEVC 4:4:4 with `cu_transquant_bypass_flag` and the identity matrix, and decodes back to exactly
  the input bytes; lossy is HEVC Main 4:2:0 with a quality from 0 to 100. Alpha, grids of 512×512
  tiles for large images, and parallel encoding of tiles and slices.

`probe()` reads the container and never decodes pixels. `decode()` produces an `Image`; `encode()`
produces a file. A bitstream that uses a coding tool this decoder does not implement — inter
prediction, dependent slices, RDPCM and the other range-extension tools beyond 4:4:4, monochrome
and lossless coding — comes back as `Error::Unsupported` naming that tool, never as wrong pixels.

## Why pure Rust

- **No C toolchain.** No `cmake`, no `pkg-config`, no `libheif`, no vendored C sources, no build
  script that shells out. `cargo build` is the whole story, which means the crate cross-compiles and
  vendors trivially.
- **`#![forbid(unsafe_code)]`.** Enforced at the crate root, not by convention. A parser bug is a
  wrong answer or a panic, not a memory-safety vulnerability.
- **Wasm-ready.** The core is `no_std` + `alloc`; `wasm32-unknown-unknown` is a checked CI target.
- **Permissive licence.** MIT OR Apache-2.0, the ordinary Rust dual licence, with no copyleft
  obligations flowing into your binary.

## The SBIO rule

**Business logic performs no I/O.** The decoding path takes `&[u8]` and returns pixels. It never
opens a file, never resolves a path, never allocates a buffer from a filename, and never touches the
network. Every filesystem convenience lives in the `io` module behind the `std` feature, and that
module does exactly one thing: read bytes, then call the same pure function you could have called.

This is not stylistic. It is what makes the core `no_std` and wasm-ready, it is what lets a fuzzer
drive the parser directly with a byte slice, and it is what keeps the interesting code testable
without a filesystem.

## API tour

```rust
pub fn decode(bytes: &[u8], options: &DecodeOptions) -> Result<Image, Error>;
pub fn probe(bytes: &[u8]) -> Result<ImageInfo, Error>;

pub struct DecodeOptions {
    pub layout: PixelLayout,
    pub max_pixels: Option<u64>,
    pub apply_transforms: bool,
    pub decode_alpha: bool,
    pub strict: bool,
    pub threads: Option<usize>,
}

pub enum PixelLayout { Rgb8, Rgba8, Bgr8, Bgra8, Gray8, Rgb16, Rgba16 }

pub struct Image {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub layout: PixelLayout,
}

pub struct ImageInfo {
    // width, height, coded_width, coded_height, bit_depth, chroma,
    // rotation, mirror, has_alpha, is_grid, grid: Option<GridInfo>,
    // has_exif, has_icc, brand
}

pub fn encode(image: &Image, options: &EncodeOptions) -> Result<Vec<u8>, Error>;

pub struct EncodeOptions {
    pub quality: Quality,          // EncodeOptions::lossless() or EncodeOptions::lossy(0..=100)
    pub threads: Option<usize>,
}

pub enum Quality { Lossless, Lossy(u8) }

// std feature only:
pub mod io {
    pub fn decode_file<P: AsRef<Path>>(path: P, options: &DecodeOptions) -> Result<Image, Error>;
    pub fn probe_file<P: AsRef<Path>>(path: P) -> Result<ImageInfo, Error>;
}
```

`DecodeOptions::default()` decodes to `PixelLayout::Rgb8` with
`max_pixels = Some(DEFAULT_MAX_PIXELS)`, where:

```rust
pub const DEFAULT_MAX_PIXELS: u64 = 268_435_456; // 256 megapixels
```

`ImageInfo` reports both the displayed size (`width`, `height`, after transforms) and the coded size
(`coded_width`, `coded_height`, before them), so a caller can tell an `irot` apart from a genuinely
tall image.

## Features

| feature | default | what it adds |
|---|---|---|
| `std` | yes | the `io` module, and `std::error::Error` for `Error` |
| `parallel` | yes | decodes grid tiles and converts colour on a `rayon` pool; implies `std` |

`rayon`, which `parallel` pulls in, is the crate's only direct dependency; it and everything under it are
MIT OR Apache-2.0. It changes *when* a sample is computed rather than what it is, and
`tests/parallel.rs` asserts byte-identical output across thread counts and every pixel layout. Turn
it off and the crate keeps working, one thread at a time, at the serial numbers
[in the benchmarks](BENCHMARKS.md#what-parallelism-bought).

## `no_std` and wasm

The core is `no_std` + `alloc`. Turn off default features to drop `std`, the `io` module and rayon:

```toml
[dependencies]
heic-rs = { version = "=0.2.1", default-features = false }
```

CI checks the wasm target on every push:

```
cargo check --target wasm32-unknown-unknown --no-default-features
```

With default features off there are zero dependencies. `criterion` is a dev-dependency for benches
only and never reaches your build.

## Security

HEIF files are untrusted input; treat them that way. The crate is `#![forbid(unsafe_code)]`, library
code contains no `unwrap`/`expect`/`panic!`, and every parser is bounds-checked and reports
`Error::Truncated` or `Error::Malformed` rather than reading past a buffer.

The main resource-exhaustion lever is yours: `DecodeOptions::max_pixels` caps the pixel count before
anything is allocated, defaulting to `DEFAULT_MAX_PIXELS` (268435456, i.e. 256 Mpx). Lower it for
hostile input; set it to `None` only when you control the files.

To report a vulnerability, see [SECURITY.md](../SECURITY.md).

## Roadmap

1. ~~Close the single-thread gap in the codec.~~ **Done.** Serial `photo-2048.heic` went from
   23.8 ms to 17.0 ms and `flat-64.heic` from 30 to 23 microseconds, which turned the one case this
   crate lost into a win. Bypass batching by long division was tried and reverted — bit-identical,
   but the divide costs about what the two to five bins it replaces cost on an M3 Max. What paid
   instead: an inverse-scan table for the last significant coefficient, dequantisation bounded by
   the coefficient extent, const-generic intra predictors, and per-block reference gathering.
   Later work halved the time again, natively and in WebAssembly (see the changelog). What is left
   is mostly entropy decoding, one decision after another, which no vector instruction helps.
2. ~~Run the fuzz targets described in [SECURITY.md](../SECURITY.md) and fix whatever they find.~~
   **Done, and kept running:** `decode`, `probe` and `boxes` (`fuzz/`) run in CI on every push. The
   one finding so far, a panic on a malformed `uuid` box, was reported from outside and fixed in 0.1.2.
3. Alpha (`auxC`) decoding end to end.
4. Portable SIMD in `src/color/kernel.rs` once `std::simd` stabilises.
5. Consider `iovl` overlay derivation and 12-bit samples, in that order.

6. ~~Encoding.~~ **Done in 0.2.0:** lossless and lossy, pure Rust, measured against every
   pure-Rust encoder in [`bench/encode/`](../bench/encode/README.md). Next for the encoder: smaller
   lossy files (rate-distortion-optimised quantisation, 32×32 transforms, more modes behind a speed
   setting), lossy 4:4:4, and 10-bit input.
