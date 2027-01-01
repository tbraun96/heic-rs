<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/mark-ondark.svg">
  <img src="assets/mark.svg" alt="heic-rs" height="72">
</picture>

# heic-rs

**The pure-Rust HEIC / HEIF image decoder and encoder.**

No C toolchain. No `unsafe`. `no_std`-friendly, wasm-ready, MIT OR Apache-2.0 —
and in the browser **2.4× faster** than `libheif-js` on a 2048×1536 image of twelve tiles.
<!-- encode-headline:start -->
Encodes lossy HEIC **2.5× as fast** as the next pure-Rust encoder at the same quality (heifer 1.12.1, Kodak suite);
lossless, heifer is 1.8x faster than heic-rs, with files 31% smaller.
<!-- encode-headline:end -->

[![crates.io](https://img.shields.io/crates/v/heic-rs.svg?style=flat-square&color=1F7A2C)](https://crates.io/crates/heic-rs)
[![docs.rs](https://img.shields.io/docsrs/heic-rs?style=flat-square)](https://docs.rs/heic-rs)
[![CI](https://img.shields.io/github/actions/workflow/status/tbraun96/heic-rs/ci.yml?style=flat-square&label=CI)](https://github.com/tbraun96/heic-rs/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg?style=flat-square)](#license)
[![MSRV](https://img.shields.io/badge/MSRV-1.85-6E6880.svg?style=flat-square)](#compatibility)
[![reference suite](https://img.shields.io/badge/Apple%20decoder%20reference-suite%20passing-1F7A2C.svg?style=flat-square)](docs/COMPAT.md#the-reference-decode-suite)
[![speed](https://img.shields.io/badge/decode-2.4%C3%97%20faster%20than%20libheif--js-1F7A2C.svg?style=flat-square)](#benchmarks)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-1F7A2C.svg?style=flat-square)](docs/DESIGN.md#why-pure-rust)
[![no_std](https://img.shields.io/badge/no__std-%2B%20alloc-6E6880.svg?style=flat-square)](docs/DESIGN.md#no_std-and-wasm)

[Quick start](#quick-start) · [Migrating from heic](#migrating-from-heic) · [Benchmarks](#benchmarks) ·
[Limits](#what-this-does-not-prove) · [FAQ](#questions-people-ask) · Website and live demo: [heic-rs.avarok.net](https://heic-rs.avarok.net)

</div>

---

**Status.** Version 0.2.2, [on crates.io](https://crates.io/crates/heic-rs); API documentation on [docs.rs](https://docs.rs/heic-rs).

**What it is.** `heic-rs` reads the HEIC and HEIF files an iPhone or a Mac produces — the ISOBMFF
container, the HEVC still-picture bitstream inside it, the grid of tiles a photograph is stored as,
the rotation and the colour — and gives you RGB, RGBA, BGR, grey or 16-bit pixels. It also writes
them: lossless HEIC that decodes back to exactly the bytes that went in, or lossy HEIC. All of it is
Rust. There is no `libheif`, no `libde265`, no `cmake`, no `build.rs` that shells out, and no
`unsafe` block anywhere in the chain.

**Why it exists.** Decoding HEIC in Rust used to mean binding to the C library `libheif`, with its C
toolchain and codec plugins. `heic-rs` is pure Rust with no C toolchain and no `unsafe`, under the
ordinary Rust dual licence, MIT OR Apache-2.0, and compiled to WebAssembly it is faster than `libheif`.

It was written for [**CertifiedCopy**](https://certified.sh), which makes a court-ready copy of a
phone and has to show the photographs on it in a browser, and is released on its own because it is
useful on its own. It is a project of **[Avarok](https://avarok.net)**.

## Quick start

```toml
[dependencies]
heic-rs = "=0.2.2" # exact: no later version reaches you before you choose it
```

```rust
use heic_rs::{decode, encode, DecodeOptions, EncodeOptions, PixelLayout};

let bytes = std::fs::read("photo.heic")?;
let info = heic_rs::probe(&bytes)?; // reads the container, decodes no pixels
println!("{}x{} bit_depth={} grid={}", info.width, info.height, info.bit_depth, info.is_grid);
let options = DecodeOptions { layout: PixelLayout::Rgba8, ..DecodeOptions::default() };
let image = decode(&bytes, &options)?; // image.data, image.width, image.height
let exact = encode(&image, &EncodeOptions::lossless())?; // decodes back to image.data
let small = encode(&image, &EncodeOptions::lossy(60))?;
std::fs::write("out.heic", small)?;
```

With the `std` feature (on by default), `heic_rs::io::decode_file` and `probe_file` take a path. Runnable
versions live in `examples/` (`cargo run --example to_png -- photo.heic out.png`); the full API is in
[DESIGN.md](docs/DESIGN.md#api-tour) and on [docs.rs](https://docs.rs/heic-rs).

## Migrating from heic

The AGPL `heic` crate and `heic-rs` both take the file's bytes and give back pixels. The dependency
is one line; the call is `heic_rs::decode` with a `DecodeOptions` that names the pixel layout:

```diff
  [dependencies]
- heic = "0.1"
+ heic-rs = "=0.2.2"
```

```rust
use heic_rs::{decode, DecodeOptions, PixelLayout};

let options = DecodeOptions::default().with_layout(PixelLayout::Rgba8);
let image = decode(&bytes, &options)?; // image.data, image.width, image.height
```

## Benchmarks

Measured on GitHub's runners, against the current version of every other package. The
[full method, the tables and the cases we lose](docs/BENCHMARKS.md) are in the benchmarks page.

**In the browser** heic-rs is faster than libheif-js, in Chromium, WebKit and Firefox. **Natively** no
pure-Rust decoder is the fastest everywhere: against the fastest other one on each file, heic-rs is
0.88 to 1.38 times as fast on arm64 and 0.74 to 1.19 times on x86-64.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/bench-decode-arm64-dark.svg">
  <img src="assets/bench-decode-arm64.svg" alt="Decode time on arm64, heic-rs against the fastest other pure-Rust decoder: flat-64 0.021 against 0.029 ms, gradient-512 1.22 against 1.08 ms, checker-1024 0.877 against 1.13 ms, photo-2048 4.46 against 5.41 ms, mountain bike clip 2.76 against 2.71 ms" width="100%">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/bench-decode-dark.svg">
  <img src="assets/bench-decode.svg" alt="Decode time on x86-64, heic-rs against the fastest other pure-Rust decoder: flat-64 0.032 against 0.039 ms, gradient-512 2.30 against 1.70 ms, checker-1024 2.39 against 2.12 ms, photo-2048 13.68 against 11.90 ms, mountain bike clip 7.36 against 5.82 ms" width="100%">
</picture>

| Workload | heic-rs | Compared with | Result | Details |
|---|---|---|---|---|
| Warm decode of `photo-2048.heic` (12 tiles), Chromium, wasm (simd build) | 29.1 ms | libheif-js 1.23.7: 69.0 ms | 2.4× faster, a seventh of the download | [browser](docs/BENCHMARKS.md#in-the-browser) |
| Lossy encode at matched quality, Kodak suite (24 images) | 495 ms | heifer 1.12.1 (4:2:0 q90, Fast): 1,245 ms | 2.5× faster | [encoding](docs/BENCHMARKS.md#encoding) |
| Colour conversion, 2048×1536 to RGB8, one thread | 8.21 ms | the crate's first kernel: 60.88 ms | 7.4× faster | [colour](docs/BENCHMARKS.md#colour-conversion) |

Every number comes from [`benches/results.json`](benches/results.json), [`bench/browser/results.jsonl`](bench/browser/results.jsonl)
or [`bench/encode/results.jsonl`](bench/encode/results.jsonl); CI fails if a chart, table or sentence disagrees with them.

### How it compares

| Crate | Language | Licence | unsafe in the crate | wasm | C toolchain needed | [dependencies](docs/DEPENDENCIES.md), all levels |
|---|---|---|---|---|---|---:|
| `heic-rs` | Rust | MIT OR Apache-2.0 | none | yes | no | 6 |
| `heif-oxide` | Rust | MIT OR Apache-2.0 | none | not checked | no | 7 |
| `heifer` | Rust | MIT OR Apache-2.0 | none | yes | no | 10 |
| `heic-decoder` | Rust | MIT OR Apache-2.0 | none | not checked | no | 12 |
| `heic` (imazen) | Rust | AGPL-3.0, or commercial | none | yes | no | 24 |
| `libheif-rs` | Rust bindings to C `libheif` | LGPL-3.0 for the library, and in practice GPL-encumbered codec plugins | yes, FFI throughout | no | yes | 21, and the C library |

Notes on each alternative, and on browser support, are in [COMPAT.md](docs/COMPAT.md#alternatives).

## What this does not prove

- **A small corpus.** Four synthetic HEICs and one clip of 90 photographs, all encoded by Apple's `sips`,
  on two kinds of GitHub runner. They are not a survey of real photo libraries or other processors.
- **Not the fastest pure-Rust decoder everywhere.** On x86-64, heifer and `heic` are faster on most of
  these files, heifer by about a quarter on the photographs.
- **The browser comparison is with libheif-js**, the most downloaded one; heifer, for one, also has a
  WebAssembly build, which is not measured here.
- **Fast is not smallest.** x265 at libheif's default preset makes smaller files; lossy is compared at matched PSNR.
- **Close to Apple, not identical everywhere.** Output is bit exact against Apple's decoder only
  where chroma is constant; elsewhere the tests assert ≥45 dB RGB and ≥55 dB luma.
- **The fixtures decode; not every HEIC will.** Coding tools this decoder does not implement come
  back as `Error::Unsupported`, never as wrong pixels — see [Compatibility](#compatibility).
- **No patent rights.** The licence covers this code, not the HEVC standard.

## Compatibility

Rust 1.85 or newer (edition 2024); CI tests stable and 1.85 on Linux, macOS and Windows, and checks
`wasm32-unknown-unknown` with default features off. Features: `std` (default; the `io` module) and
`parallel` (default; tiles and colour on a `rayon` pool, byte-identical output on any thread count).

- **Reads** the brands `heic`, `heix`, `heim`, `heis`, `hevc`, `mif1`, `msf1`; single images and
  `grid` derivations; `irot`, `imir`, `clap`; EXIF and ICC; 8- and 10-bit; 4:2:0, 4:2:2, 4:4:4 and
  monochrome; Main, Main 10 and Main Still Picture; lossless pictures.
- **Writes** 8-bit RGB, RGBA, BGR, BGRA and grey: lossless (bit exact, HEVC 4:4:4) or lossy (HEVC
  Main 4:2:0), with alpha and grids.
- **Not supported**, reported as `Error::Unsupported`: AVIF, image sequences, `iovl` overlays, inter
  prediction, and the range-extension tools beyond lossless, 4:4:4 and monochrome.

The full list, the conformance suites and the alternatives are in [docs/COMPAT.md](docs/COMPAT.md).

## Correctness

`heic-rs` measures its correctness against the **platform decoder**, not against another Rust crate.
Fixtures are encoded with macOS `sips`, and the ground truth is Apple's own decode of each one. Where
a fixture's chroma is constant the comparison is asserted **bit exact**, including a 2×2 grid;
everywhere else the tests assert a floor on RGB and on luma three to five decibels under what is
measured. The encoder's correctness is a property: in lossless mode the decoded pixels equal the
input, checked by `heic-rs` itself and, in a second CI job, by libheif's `heif-dec`. Every fixture,
its numbers and the round-trip suite are in [COMPAT.md](docs/COMPAT.md#the-reference-decode-suite).

## How it works

The container parser walks the ISOBMFF boxes and the `meta` item graph; the HEVC decoder implements CABAC,
the coding quadtree, intra prediction, the inverse transforms, dequantisation, deblocking and SAO. A grid's
tiles are independent coded pictures, so they decode in parallel, read in place rather than composed into a
canvas. Colour conversion is integer fixed point, within one least significant bit of the `f32` reference.
Decoding takes `&[u8]` and performs no I/O, which keeps the core `no_std` and fuzzable. The details, the
public API and the roadmap are in [docs/DESIGN.md](docs/DESIGN.md).

## Questions people ask

**Is there a pure-Rust HEIC decoder?** Yes — this one. `heic-rs` implements the ISOBMFF/HEIF
container and the HEVC still-picture decoder itself, in Rust, with `#![forbid(unsafe_code)]` at the
crate root. There are others, among them `heic` by imazen (AGPL-3.0), `heifer`, `heif-oxide` and
`heic-decoder`; the [benchmarks](docs/BENCHMARKS.md#against-the-other-pure-rust-decoders) measure all of them.

**Is heic-rs faster than the heic crate?** On arm64 yes, 1.3 to 1.5 times on the files measured; on
x86-64 it depends on the file, from 0.81 to 1.19 times. Both, and three more decoders, are in
[the tables](docs/BENCHMARKS.md#against-the-other-pure-rust-decoders).

**Can I decode HEIC in WebAssembly?** Yes: turn default features off. `wasm/` is the wrapper
[heic-rs.avarok.net](https://heic-rs.avarok.net) uses to race heic-rs against libheif-js on your device.

**Does it need libheif, libde265, or a C compiler?** No. With default features off the crate has
zero dependencies; with them on it has one, `rayon`, which brings five of its own.

**Can I use it in a commercial or closed-source product?** Yes. MIT OR Apache-2.0, with no copyleft
obligation flowing into your binary. The licence grants no patent rights in the HEVC standard itself
— the same question for every HEVC decoder.

**How do I migrate from the heic crate?** Change one line in `Cargo.toml` and call `heic_rs::decode`
with a `DecodeOptions`; see [migrating from heic](#migrating-from-heic).

**Does it decode iPhone photos?** Yes. Above 512 px on a side, HEIC photographs are stored as a
`grid` of 512×512 tiles — 4032×3024 arrives as 8 columns by 6 rows — and `heic-rs` composes grids.

**Does it encode HEIC?** Yes, since 0.2.0: lossless (bit exact) and lossy. The
[encoder tables](docs/BENCHMARKS.md#encoding) measure every pure-Rust encoder that works.

**Does it decode AVIF?** No. AVIF is AV1 in the same container family; the error names it.

**Is it safe to point at a file from the internet?** That is what it is built for. The crate is
`#![forbid(unsafe_code)]`, library code contains no `unwrap`/`expect`/`panic!`, and
`DecodeOptions::max_pixels` caps the allocation before it happens.

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md). HEIF files are
untrusted input; to report a vulnerability, see [SECURITY.md](SECURITY.md). The fuzz targets in
`fuzz/` run in CI on every push.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

The HEVC decoder is an independent implementation written from the published specification text. No
code was taken from any GPL, LGPL or AGPL decoder; [NOTICE](NOTICE) records what was consulted and
for what. Note that this licence grants no patent rights in the HEVC standard itself.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this
crate by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any
additional terms or conditions.

---
<!-- more-software:begin -->Enjoy superior, free, open-source, non-GPL licensed software? Consider following Thomas Braun
([GitHub](https://github.com/tbraun96) ◆ [thomaspbraun.com](https://thomaspbraun.com) ◆ [LinkedIn](https://linkedin.com/in/tpbraun) ◆ [Medium Blog](https://blog.thomaspbraun.com/)).
Here's a list of more software: [leafmark](https://leafmark.avarok.net) (PDF to Markdown) ◆ [scribal](https://scribal.avarok.net) (HTML to Markdown) ◆ [perennial](https://perennial.avarok.net) (persistent collections) ◆ [tinto](https://tinto.avarok.net) (terminal colours) ◆ [heapdex](https://heapdex.avarok.net) (indexed priority queue) ◆ [glance](https://glance.avarok.net/) (accessibility checker) ◆ [swath](https://swath.avarok.net) (image processing) ◆ [contourist](https://contourist.avarok.net) (bitmap to SVG tracing) ◆ [figtrim](https://figtrim.avarok.net) (short float formatting) ◆ [hueline](https://hueline.avarok.net) (ANSI to HTML) ◆ [spanwise](https://spanwise.avarok.net) (intervals for Python) ◆ [vtgrid](https://vtgrid.avarok.net) (terminal screen for Python) ◆ [geocrumb](https://geocrumb.avarok.net) (geohashes for Python) ◆ [flintstack](https://flintstack.avarok.net) (flame graphs) ◆ [leaptick](https://leaptick.avarok.net) (time scales and epochs) ◆ [atlas](https://atlasinference.io) (LLM inference engine) ◆ [dgx-vllm](https://github.com/Avarok-Cybersecurity/dgx-vllm) (vLLM for DGX) ◆ [Citadel Workspace](https://work.avarok.net) (post-quantum workspace) ◆ [Citadel Protocol SDK](https://avarok.net) (post-quantum encryption SDK) ◆ [vortex](https://vortex.avarok.net) (worker pool) ◆ [zstd-rs](https://zstd-rs.avarok.net) (Zstandard codec) ◆ [rsadb](https://rsadb.avarok.net) (Android Debug Bridge client) ◆ [lattice-db](https://avarok-cybersecurity.github.io/lattice-db/) (graph and vector database) ◆ [rillz](https://github.com/Avarok-Cybersecurity/rillz) (small-frame lossless codec) ◆ [geoharness](https://geo.avarok.net) (site build and deploy) ◆ [ccox](https://github.com/Avarok-Cybersecurity/ccox) (code compliance checks) ◆ [atsgate](https://ats.express) (resume scorer)<!-- more-software:end -->
