# heic-rs benchmarks

Every measurement behind the numbers in the [README](../README.md#benchmarks), with its method, its
machine and the cases heic-rs loses. Native decode numbers come from
[`benches/results.json`](../benches/results.json), browser numbers from
[`bench/browser/results.jsonl`](../bench/browser/results.jsonl) and encoder numbers from
[`bench/encode/results.jsonl`](../bench/encode/results.jsonl). CI fails if a table here or a sentence
in the README stops agreeing with those files (`scripts/bench-tables.py --check`,
`scripts/check-facts.py`, `bench/encode/summary.py --check`).

## Encoding

Measured on a GitHub runner (x86-64, four threads) against every pure-Rust HEIC or HEVC encoder that works, and against
libheif with x265 for context: 8-bit RGB in memory to a file in memory, the median of five rounds
after a warm-up, every output decoded back and scored. [`bench/encode/`](../bench/encode/README.md) has
the method, the survey of who was measured and why, all four lossy qualities, and the synthetic
images; these tables are printed from its `results.jsonl` by `bench/encode/summary.py`, and CI fails
if they stop agreeing.

<!-- encode-summary:start -->
Lossless, Kodak suite (24 images):

| Encoder | Configuration | Total time | MP/s | vs heic-rs | Total size | Size vs heic-rs | Exact |
|---|---|---:|---:|---:|---:|---:|---:|
| heifer 1.12.1 | Lossless, Fast | 243 ms | 38.8 | 1.8x faster | 12.10 MB | 0.694 | 24/24 |
| heifer 1.12.1 | Lossless, Medium | 266 ms | 35.4 | 1.7x faster | 12.09 MB | 0.694 | 24/24 |
| heic-rs 0.2.2 | lossless | 444 ms | 21.2 | 1.0x | 17.42 MB | 1.000 | 24/24 |
| heifer 1.12.1 | Lossless, Fast, 1 thread | 582 ms | 16.2 | 1.3x slower | 12.10 MB | 0.694 | 24/24 |
| oxideav-heif 0.0.18 | pcm (uncompressed) | 649 ms | 14.5 | 1.5x slower | 28.42 MB | 1.631 | 24/24 |
| heic-rs 0.2.2 | lossless, 1 thread | 1,062 ms | 8.9 | 2.4x slower | 17.42 MB | 1.000 | 24/24 |
| libheif + x265 1.21.2 / 4.1+1-1d117be | lossless 4:4:4, matrix 0, preset ultrafast | 1,775 ms | 5.3 | 4.0x slower | 18.56 MB | 1.065 | 24/24 |
| hpvca 0.2.6 | lossless 4:4:4, Fast | 4,140 ms | 2.3 | 9.3x slower | 16.99 MB | 0.975 | 24/24 |
| libheif + x265 1.21.2 / 4.1+1-1d117be | lossless 4:4:4, matrix 0, preset slow (libheif's default) | 4,764 ms | 2.0 | 10.7x slower | 16.67 MB | 0.957 | 24/24 |
| jflib-img-heif 0.2.3 | IOF_LOSSLESS | 6,733 ms | 1.4 | 15.2x slower | 17.82 MB | 1.023 | 24/24 |
| still265 0.6.2 | RGB 4:4:4 qp0, Fast (near-lossless) | 9,407 ms | 1.0 | 21.2x slower | 18.34 MB | 1.053 | 0/24 |

Lossy at matched quality, Kodak suite: for each encoder, the setting (of qualities 30, 50, 70, 90) whose PSNR is nearest heic-rs's at quality 70:

| Encoder | Setting | Mean RGB PSNR | Total size | Total time | vs heic-rs |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.2 | q70 | 41.50 dB | 3,358 KB | 495 ms | 1.0x |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q70, preset ultrafast | 42.49 dB | 4,064 KB | 924 ms | 1.9x slower |
| heifer 1.12.1 | 4:2:0 q90, Fast | 41.59 dB | 3,356 KB | 1,245 ms | 2.5x slower |
| heifer 1.12.1 | 4:2:0 q90, Medium | 41.43 dB | 3,316 KB | 1,565 ms | 3.2x slower |
| nanocodec 0.18.0 | qp26 | 40.72 dB | 2,820 KB | 3,329 ms | 6.7x slower |
| hpvca 0.2.6 | 4:2:0 q90, Fast | 40.23 dB | 2,626 KB | 4,367 ms | 8.8x slower |
| still265 0.6.2 | qp15, Fast | 41.47 dB | 3,184 KB | 4,696 ms | 9.5x slower |
| oxideav-heif 0.0.18 | qp15 | 41.21 dB | 3,276 KB | 5,133 ms | 10.4x slower |
| jflib-img-heif 0.2.3 | 4:2:0 q90 | 40.94 dB | 3,002 KB | 5,671 ms | 11.5x slower |
| effectcraft-hevcenc 0.9.2 | constant qp15 | 41.14 dB | 3,151 KB | 5,707 ms | 11.5x slower |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q70, preset slow (libheif's default) | 42.19 dB | 3,607 KB | 6,528 ms | 13.2x slower |
| zvidlib-hevc-encoder 0.5.1026 | qp15, RGBA in | 40.49 dB | 3,204 KB | 8,032 ms | 16.2x slower |
<!-- encode-summary:end -->

Where heic-rs loses: **lossless, heifer is both faster and smaller.** Its files use cross-component
prediction, which heic-rs neither writes nor reads. (Version 1.9.0 was the slower one, in December 2026.)
And x265 at libheif's default preset makes smaller files, a few percent in lossless and more quality
per byte in lossy, because it searches far more than heic-rs does. Nominal qualities mean different things
to different encoders, so the lossy comparison is made at matched PSNR, not at matched settings. heic-rs
codes a picture as independent slices of 128 rows, and a large image as a grid of 512×512 tiles, so it uses
every core even on one image; the split depends only on the size, so the output never depends on the threads.

## Against the other pure-Rust decoders

How `heic-rs` compares with four other decoders written in Rust, each in the version current at the time
of measuring.

**Method.** Whole file in, RGB8 out: open, walk the container, decode every tile, compose, convert
colour. In the words `benches/results.json` records it in: "Whole file in, RGB8 out. One warm-up discarded, best of nine, decoders run alternately, the cycle repeated ten times, lowest reported."
All of them run in one process ([`bench/native/`](../bench/native/src/main.rs)), so whatever else the
machine was doing hit them equally. The four HEICs are made from our own synthetic PNGs with `sips`; the
mountain bike clip is the live demo's, 90 pictures of a real ride, also encoded with `sips`. Every
decoder runs on all threads, through its own shortest way to 8-bit RGB. heif-oxide also converts to
sRGB, which it has no option to leave out.

<!-- bench-machine:start -->
**Machines.** GitHub's runners, in [one run](https://github.com/tbraun96/heic-rs/actions/runs/53096272247) of the Measure workflow: x86-64 (AMD EPYC 7763 64-Core Processor, 4 threads, Ubuntu 26.04.1 LTS, rustc 1.101.0), and arm64 (Neoverse-V3, 4 threads, Ubuntu 24.04.5 LTS, rustc 1.101.0).
<!-- bench-machine:end -->

<!-- bench-decode:start -->
x86-64:

| file | pixels | `heic-rs` | `heic` 0.2.1 | `heif-oxide` 0.4.0 | `heic-decoder` 0.1.1 | `heifer` 1.12.1 | `heic-rs`, one thread |
|---|---|---:|---:|---:|---:|---:|---:|
| flat-64.heic | 64x64 | **0.032 ms** | 0.039 ms | 0.256 ms | 0.114 ms | 0.128 ms | 0.033 ms |
| gradient-512.heic | 512x512 | 2.30 ms | 1.86 ms | 5.16 ms | 3.75 ms | **1.70 ms** | 2.31 ms |
| checker-1024.heic | 1024x1024 | 2.39 ms | **2.12 ms** | 12.82 ms | 4.86 ms | 2.69 ms | 4.98 ms |
| photo-2048.heic | 2048x1536 | 13.68 ms | 12.04 ms | 61.09 ms | 33.78 ms | **11.90 ms** | 30.83 ms |
| mountain bike clip, median of 90 | 1280x720 | 7.36 ms | 7.14 ms | 30.38 ms | 15.26 ms | **5.82 ms** | 16.76 ms |

arm64:

| file | pixels | `heic-rs` | `heic` 0.2.1 | `heif-oxide` 0.4.0 | `heic-decoder` 0.1.1 | `heifer` 1.12.1 | `heic-rs`, one thread |
|---|---|---:|---:|---:|---:|---:|---:|
| flat-64.heic | 64x64 | **0.021 ms** | 0.029 ms | 0.112 ms | 0.056 ms | 0.056 ms | 0.021 ms |
| gradient-512.heic | 512x512 | 1.22 ms | 1.59 ms | 2.61 ms | 1.93 ms | **1.08 ms** | 1.23 ms |
| checker-1024.heic | 1024x1024 | **0.877 ms** | 1.13 ms | 5.94 ms | 1.99 ms | 1.26 ms | 3.23 ms |
| photo-2048.heic | 2048x1536 | **4.46 ms** | 5.79 ms | 27.56 ms | 13.68 ms | 5.41 ms | 17.12 ms |
| mountain bike clip, median of 90 | 1280x720 | 2.76 ms | 4.14 ms | 15.27 ms | 5.95 ms | **2.71 ms** | 9.61 ms |
<!-- bench-decode:end -->

Bold is the fastest. `heic` is AGPL-3.0 or commercial; the others are MIT OR Apache-2.0.

**No decoder is the fastest everywhere.** Against the fastest other decoder on each file, `heic-rs` is 0.88 to 1.38 times
as fast on arm64 and 0.74 to 1.19 times on x86-64. On x86-64 it is the fastest only on the smallest
file, and heifer decodes the photographs of the clip in about four fifths of the time. Against `heic`
alone it is 1.3 to 1.5 times as fast on arm64, and 0.81 to 1.19 times on x86-64. One thing that differs
there: `heic-rs` picks no code at run time, so it has what the compiler makes of its loops for the
baseline instruction set of x86-64.

**Compared with earlier versions of this page.** It said 4.28x on the twelve-tile picture. That was
`heic-rs` 0.1.5 against `heic` 0.1.6 on an Apple M3 Max with 16 threads. `heic` has become much faster
since, and these machines have four threads.

## In the browser

Compiled to WebAssembly, against what web pages use to decode HEIC today: libheif compiled to wasm,
as the npm package [`libheif-js`](https://www.npmjs.com/package/libheif-js), the most downloaded
way to do it. Chromium, each decoder in its own Web Worker, the same file, one at a time in random
order, nine runs each. Every row comes from [`bench/browser/results.jsonl`](../bench/browser/results.jsonl),
printed by `node bench/browser/summary.mjs`; the method and the machine are in
[`bench/browser/README.md`](../bench/browser/README.md).

| heic-rs build | Image | Package | Version | Weekly downloads | Cold (median) | Warm decode (median) | Payload (gzip) | Output | PSNR vs libheif-js |
|---|---|---|---|---|---|---|---|---|---|
| baseline | checker-1024.heic | libheif-js | 1.23.7 | 7,529,950 | 84.6 ms | 10.8 ms (n=9) | 1988 KB (702 KB) | 1024×1024 | identical |
| baseline | checker-1024.heic | heic-rs | 0.2.2 | — | 46.6 ms | 8.9 ms (n=9) | 257 KB (99 KB) | 1024×1024 | (reference) |
| baseline | photo-2048.heic | libheif-js | 1.23.7 | 7,529,950 | 163 ms | 68.2 ms (n=9) | 1988 KB (702 KB) | 2048×1536 | 51.8 dB |
| baseline | photo-2048.heic | heic-rs | 0.2.2 | — | 100 ms | 46.2 ms (n=9) | 257 KB (99 KB) | 2048×1536 | (reference) |
| simd | checker-1024.heic | libheif-js | 1.23.7 | 7,529,950 | 99.3 ms | 10.6 ms (n=9) | 1988 KB (702 KB) | 1024×1024 | identical |
| simd | checker-1024.heic | heic-rs | 0.2.2 | — | 39.4 ms | 6.3 ms (n=9) | 293 KB (103 KB) | 1024×1024 | (reference) |
| simd | photo-2048.heic | libheif-js | 1.23.7 | 7,529,950 | 168 ms | 69.0 ms (n=9) | 1988 KB (702 KB) | 2048×1536 | 51.8 dB |
| simd | photo-2048.heic | heic-rs | 0.2.2 | — | 79.3 ms | 29.1 ms (n=9) | 293 KB (103 KB) | 2048×1536 | (reference) |

Cold is a fresh worker: download, compile, start-up and the first decode. Warm is a decode in a
worker that has decoded before. The site serves the `simd` build. Both builds are faster than
libheif-js on both images, warm and cold; `simd` is the faster one, from a seventh of libheif-js's
download. [heic-rs.avarok.net](https://heic-rs.avarok.net) runs the same race on your device.

## What parallelism bought

The x86-64 run again, `DecodeOptions::threads` set to `Some(1)` against the default pool, which is four
threads here. `Some(1)` is the serial code itself, not a one-worker pool, so this is also what a build
without the `parallel` feature does.

<!-- bench-parallel:start -->
| file | serial | pooled | speed-up | tiles |
|---|---:|---:|---:|---:|
| `flat-64.heic` | 0.033 ms | 0.032 ms | 1.0x | 1 |
| `gradient-512.heic` | 2.31 ms | 2.30 ms | 1.0x | 1 |
| `checker-1024.heic` | 4.98 ms | 2.39 ms | 2.1x | 4 |
| `photo-2048.heic` | 30.83 ms | 13.68 ms | 2.3x | 12 |
<!-- bench-parallel:end -->

A grid's tiles are independent pictures, so they can be decoded at the same time, as far as there are
cores. A single-tile image has nothing to spread and lands within noise of serial either way.

Colour conversion parallelises separately, and on its own is worth this (`color_threads` in
`benches/decode.rs`, 4:2:0 to RGB8):

<!-- bench-threads:start -->
| size | serial | pooled | speed-up | pooled in a decode? |
|---|---:|---:|---:|---|
| 512x512 | 0.687 ms | 0.689 ms | 1.0x | **no**: below the floor |
| 1024x1024 | 2.75 ms | 1.39 ms | 2.0x | yes |
| 2048x1536 | 8.20 ms | 4.03 ms | 2.0x | yes |
| 4032x3024 | 47.99 ms | 21.12 ms | 2.3x | yes |
<!-- bench-threads:end -->

Below 768x768 colour runs on one thread whatever the option says: in a real decode of a small picture
the workers have slept through the codec, and waking them costs more than the conversion saves.

`DecodeOptions::threads` is the knob: `None` for rayon's pool (or the pool you are already inside),
`Some(1)` for this thread, `Some(n)` for a private pool of `n`. A private pool built inside a pool of
your own is a *nested* pool and the two will oversubscribe the machine; pass `None` there.

## Container and compositing

```
cargo bench
```

The x86-64 machine above, criterion's median of its default measurement window.

<!-- bench-container:start -->
| group | case | median |
|---|---|---:|
| `container_parse` | `flat-64.heic` (single item) | 998 ns |
| `container_parse` | `checker-1024.heic` (2x2 grid) | 2.22 us |
| `container_parse` | `photo-2048.heic` (3x4 grid, 13 items) | 4.55 us |
| `grid_compose` | 2x2 tiles into 1024x1024 | 0.138 ms |
| `grid_compose` | 3x4 tiles into 2048x1536 | 0.438 ms |
| `grid_compose` | 6x8 tiles into 4032x3024 (the iPhone shape) | 4.31 ms |
<!-- bench-container:end -->

Reading the container takes a few microseconds, also for a thirteen-item file.

`grid_compose` is measured but **a decode no longer calls it.** The decoder reads tiles in place through
`grid::Mosaic`, which copies the segments of a row it needs into a band's scratch inside the parallel
work, so no canvas the size of the picture is allocated. `compose` remains for the alpha plane and the
public API, and `tests/mosaic.rs` pins the two to each other byte for byte on an overhanging grid.

## Colour conversion

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/bench-color-dark.svg">
  <img src="../assets/bench-color.svg" alt="Colour conversion before and after the fused fixed-point rewrite: 2048x1536 to RGB8 went from 60.88 ms to 8.21 ms, 7.4x" width="100%">
</picture>

The colour step was the slow part of this crate and is no longer. It used to materialise two
full-resolution chroma planes and then run a scalar `f32` matrix with a bounds-checked index per
sample; it now expands chroma one row at a time into a reused pair of row buffers and applies an
integer fixed-point matrix through one loop per pixel layout. `color_convert` covers every size,
sampling, depth and layout (the table leaves the largest size out), **on one thread**; the pooled numbers are in
[what parallelism bought](#what-parallelism-bought) above. Before and after are measured in the same
run, on the x86-64 machine:

<!-- bench-color:start -->
| case | before | after | after, Mpx/s |
|---|---:|---:|---:|
| 512x512 4:2:0 8-bit Rgb8 | 5.01 ms | **0.686 ms** | 382 |
| 512x512 4:2:0 8-bit Rgba8 | 5.37 ms | **0.688 ms** | 381 |
| 512x512 4:2:0 8-bit Gray8 | - | **0.136 ms** | 1924 |
| 512x512 4:4:4 8-bit Rgb8 | - | **0.685 ms** | 383 |
| 512x512 4:2:0 10-bit Rgb8 | - | **0.685 ms** | 382 |
| 512x512 4:2:0 8-bit Rgb16 | 4.29 ms | **0.689 ms** | 380 |
| 2048x1536 4:2:0 8-bit Rgb8 | 60.88 ms | **8.21 ms** | 383 |
| 2048x1536 4:2:0 8-bit Rgba8 | 65.45 ms | **8.25 ms** | 381 |
| 2048x1536 4:2:0 8-bit Gray8 | - | **1.63 ms** | 1933 |
| 2048x1536 4:4:4 8-bit Rgb8 | - | **8.56 ms** | 368 |
| 2048x1536 4:2:0 10-bit Rgb8 | - | **8.20 ms** | 384 |
| 2048x1536 4:2:0 8-bit Rgb16 | 52.09 ms | **8.32 ms** | 378 |
<!-- bench-color:end -->

A dash means the old benchmark did not have the case. 2048x1536 to Rgb8 went from
60.88 ms to 8.21 ms, **7.4x**. That is still about a quarter of decoding such a picture on one thread of this machine.

**What is left.** The remaining cost is the interleaved narrow store. Grey output, which writes one
byte per pixel, runs at about five times the RGB rate on exactly the same matrix, so the
matrix is not what the RGB cases are waiting for; the three- and four-byte interleaved writes are.
Removing that would mean hand-written NEON and SSE with `unsafe` (or `core::arch` intrinsics, which
are `unsafe` to call), and `#![forbid(unsafe_code)]` is a promise this crate keeps. Portable SIMD
would remove it safely, and is nightly-only today; when `std::simd` stabilises, the kernels in
`src/color/kernel.rs` are where it goes.

The conversion is fixed point, and says so: every channel is within **one least significant bit** of
the same conversion in `f32`. `tests/color_fixed.rs` holds a float reference and asserts that bound
over a randomised sweep of 600 combinations of depth, range, matrix, chroma sampling and layout,
including odd widths and heights so the edge clamps are exercised.

