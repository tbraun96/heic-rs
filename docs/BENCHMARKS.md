# heic-rs benchmarks

Every measurement behind the numbers in the [README](../README.md#benchmarks), with its method, its
machine and the cases heic-rs loses. Native decode numbers come from
[`benches/results.json`](../benches/results.json), browser numbers from
[`bench/browser/results.jsonl`](../bench/browser/results.jsonl) and encoder numbers from
[`bench/encode/results.jsonl`](../bench/encode/results.jsonl). CI fails if a table here or a sentence
in the README stops agreeing with those files (`scripts/bench-graph.py --check-tables`,
`scripts/check-facts.py`, `bench/encode/summary.py --check`).

## Encoding

Measured on an Apple M3 Max against every pure-Rust HEIC or HEVC encoder that works, and against
libheif with x265 for context: 8-bit RGB in memory to a file in memory, the median of five rounds
after a warm-up, every output decoded back and scored. [`bench/encode/`](../bench/encode/README.md) has
the method, the survey of who was measured and why, all four lossy qualities, and the synthetic
images; these tables are printed from its `results.jsonl` by `bench/encode/summary.py`, and CI fails
if they stop agreeing.

<!-- encode-summary:start -->
Lossless, Kodak suite (24 images):

| Encoder | Configuration | Total time | MP/s | vs heic-rs | Total size | Size vs heic-rs | Exact |
|---|---|---:|---:|---:|---:|---:|---:|
| heic-rs 0.2.0 | lossless | 127 ms | 74.5 | 1.0x | 17.42 MB | 1.000 | 24/24 |
| oxideav-heif 0.0.16 | pcm (uncompressed) | 659 ms | 14.3 | 5.2x slower | 28.42 MB | 1.631 | 24/24 |
| heic-rs 0.2.0 | lossless, 1 thread | 724 ms | 13.0 | 5.7x slower | 17.42 MB | 1.000 | 24/24 |
| libheif + x265 1.23.7 / 4.4 | lossless 4:4:4, matrix 0, preset ultrafast | 1,182 ms | 8.0 | 9.3x slower | 18.56 MB | 1.065 | 24/24 |
| heifer 1.9.0 | Lossless, Fast | 2,881 ms | 3.3 | 22.7x slower | 17.45 MB | 1.002 | 24/24 |
| libheif + x265 1.23.7 / 4.4 | lossless 4:4:4, matrix 0, preset slow (libheif's default) | 3,059 ms | 3.1 | 24.2x slower | 16.67 MB | 0.957 | 24/24 |
| still265 0.6.1 | RGB 4:4:4 qp0, Fast (near-lossless) | 4,672 ms | 2.0 | 36.9x slower | 18.49 MB | 1.062 | 0/24 |
| jflib-img-heif 0.2.2 | IOF_LOSSLESS | 4,873 ms | 1.9 | 38.5x slower | 17.82 MB | 1.023 | 24/24 |
| hpvca 0.2.4 | lossless 4:4:4, Fast | 4,994 ms | 1.9 | 39.4x slower | 16.99 MB | 0.975 | 24/24 |
| heifer 1.9.0 | Lossless, Medium | 5,240 ms | 1.8 | 41.4x slower | 16.54 MB | 0.949 | 24/24 |
| heifer 1.9.0 | Lossless, Fast, 1 thread | 6,456 ms | 1.5 | 51.0x slower | 17.45 MB | 1.002 | 24/24 |

Lossy at matched quality, Kodak suite: for each encoder, the setting (of qualities 30, 50, 70, 90) whose PSNR is nearest heic-rs's at quality 70:

| Encoder | Setting | Mean RGB PSNR | Total size | Total time | vs heic-rs |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.0 | q70 | 41.50 dB | 3,358 KB | 192 ms | 1.0x |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q70, preset ultrafast | 42.49 dB | 4,064 KB | 966 ms | 5.0x slower |
| heifer 1.9.0 | 4:2:0 q90, Fast | 41.74 dB | 3,474 KB | 1,495 ms | 7.8x slower |
| nanocodec 0.13.1 | qp26 | 40.67 dB | 2,764 KB | 2,164 ms | 11.3x slower |
| still265 0.6.1 | qp15, Fast | 41.33 dB | 3,232 KB | 3,269 ms | 17.0x slower |
| jflib-img-heif 0.2.2 | 4:2:0 q90 | 40.94 dB | 3,002 KB | 4,050 ms | 21.1x slower |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q70, preset slow (libheif's default) | 42.19 dB | 3,607 KB | 4,474 ms | 23.3x slower |
| effectcraft-hevcenc 0.9.2 | constant qp15 | 41.14 dB | 3,151 KB | 4,584 ms | 23.9x slower |
| oxideav-heif 0.0.16 | qp15 | 41.21 dB | 3,276 KB | 4,762 ms | 24.8x slower |
| heifer 1.9.0 | 4:2:0 q90, Medium | 42.04 dB | 3,535 KB | 4,782 ms | 24.9x slower |
| hpvca 0.2.4 | 4:2:0 q90, Fast | 40.18 dB | 2,626 KB | 5,804 ms | 30.2x slower |
| zvidlib-hevc-encoder 0.5.1015 | qp15, RGBA in | 40.49 dB | 3,204 KB | 8,500 ms | 44.3x slower |
<!-- encode-summary:end -->

Where heic-rs loses: x265 at libheif's default preset makes smaller files — a few percent in
lossless, and more quality per byte in lossy — because it searches far more than heic-rs does;
heic-rs is built for speed, and it is the slowest row of the lossy table that buys x265 its sizes.
Nominal qualities mean different things to different encoders, which is why the lossy comparison is
made at matched PSNR rather than at matched settings. heic-rs uses every core even on one image: a
picture is coded as independent slices of 128 rows, and a large image as a grid of 512×512 tiles;
the split depends only on the image size, so the output is the same on any number of threads.

## Against the `heic` crate

How `heic-rs` compares with the other pure-Rust decoder, measured rather than claimed.

**Method.** Whole file in, RGB8 out — open, walk the container, decode every tile, compose, convert
colour. In the words `benches/results.json` records it in: "Whole file in, RGB8 out. One warm-up discarded, best of nine, decoders run alternately, the cycle repeated ten times, lowest reported."
Running them alternately means whatever else the machine was doing hit both equally. The same corpus of four HEICs for both,
generated from our own synthetic PNGs with `sips`. Our column comes from `examples/throughput.rs`,
which takes a directory of HEICs, so the harness can be pointed at either decoder and the two
columns are the same measurement.

**Machine.** Apple M3 Max — 12 performance cores, 4 efficiency — macOS 27.0, 64 GB, `rustc 1.98.0`,
`--release`. `heic-rs` on rayon's default pool, which is 16 threads here. The alternative is the
`heic` crate by imazen 0.1.6 with `std` and its own `parallel` feature, which is the configuration
its README recommends.

| file | pixels | `heic-rs` | `heic` (AGPL) | ratio | throughput |
|---|---|---|---|---|---|
| `flat-64.heic` | 64x64 | **0.023 ms** | 0.025 ms | 1.07x | 177 against 165 Mpx/s |
| `gradient-512.heic` | 512x512 | **1.42 ms** | 2.30 ms | 1.62x | 185 against 114 Mpx/s |
| `checker-1024.heic` | 1024x1024 | **2.60 ms** | 4.94 ms | 1.90x | 403 against 212 Mpx/s |
| `photo-2048.heic` | 2048x1536 | **1.77 ms** | 7.58 ms | 4.28x | 1777 against 415 Mpx/s |

Bold is the faster of the two.

**Where we win, and why.** Two separate things, and it is worth keeping them apart. On anything
stored as a grid — which on macOS is anything above 512 px on a side, so every photograph — the tiles
are independent coded pictures and we decode them at the same time; `photo-2048.heic` is twelve
512x512 tiles. But the serial decoder is also faster now: that same picture takes 17.0 ms on one
thread, against 23.8 ms before the entropy and reconstruction work, so roughly a third of the 4.28x
is single-threaded and would survive with the `parallel` feature switched off.

**The case we used to lose.** `flat-64.heic` is 64x64, a single coded picture, 4096 pixels: no grid
to spread, and the colour pass is over in three microseconds, so the number is the serial codec and
nothing else. It read 30 microseconds against 23 — a third slower — and that was the first item on
the roadmap. It now reads **23.2 against 24.9**. What closed it was not one change: finding the last
significant coefficient by table lookup instead of walking the scan backwards, bounding
dequantisation by the extent of the coefficients that exist, gathering intra reference samples once
per block instead of per sample, and not waking a thread pool for a picture too small to pay for it.
The margin is thin and it is one file; it is reported here rather than rounded away.

## In the browser

Compiled to WebAssembly, against what web pages use to decode HEIC today: libheif compiled to wasm,
as the npm package [`libheif-js`](https://www.npmjs.com/package/libheif-js), the most downloaded
way to do it. Chromium, each decoder in its own Web Worker, the same file, one at a time in random
order, nine runs each. Every row comes from [`bench/browser/results.jsonl`](../bench/browser/results.jsonl),
printed by `node bench/browser/summary.mjs`; the method and the machine are in
[`bench/browser/README.md`](../bench/browser/README.md).

| heic-rs build | Image | Package | Version | Weekly downloads | Cold (median) | Warm decode (median) | Payload (gzip) | Output | PSNR vs libheif-js |
|---|---|---|---|---|---|---|---|---|---|
| baseline | checker-1024.heic | libheif-js | 1.23.5 | 5,360,107 | 49.4 ms | 5.1 ms (n=9) | 1997 KB (697 KB) | 1024×1024 | identical |
| baseline | checker-1024.heic | heic-rs | 0.1.5 | — | 22.9 ms | 6.3 ms (n=9) | 232 KB (91 KB) | 1024×1024 | (reference) |
| baseline | photo-2048.heic | libheif-js | 1.23.5 | 5,360,107 | 87.7 ms | 35.5 ms (n=9) | 1997 KB (697 KB) | 2048×1536 | 51.8 dB |
| baseline | photo-2048.heic | heic-rs | 0.1.5 | — | 62.3 ms | 36.0 ms (n=9) | 232 KB (91 KB) | 2048×1536 | (reference) |
| simd | checker-1024.heic | libheif-js | 1.23.5 | 5,360,107 | 48.1 ms | 4.8 ms (n=9) | 1997 KB (697 KB) | 1024×1024 | identical |
| simd | checker-1024.heic | heic-rs | 0.1.5 | — | 18.5 ms | 4.4 ms (n=9) | 278 KB (96 KB) | 1024×1024 | (reference) |
| simd | photo-2048.heic | libheif-js | 1.23.5 | 5,360,107 | 88.1 ms | 34.7 ms (n=9) | 1997 KB (697 KB) | 2048×1536 | 51.8 dB |
| simd | photo-2048.heic | heic-rs | 0.1.5 | — | 43.0 ms | 24.2 ms (n=9) | 278 KB (96 KB) | 2048×1536 | (reference) |

Cold is a fresh worker: download, compile, start-up and the first decode. Warm is a decode in a
worker that has decoded before. The site serves the `simd` build, which is faster than libheif-js on
both images, warm and cold, from a seventh of the download. The `baseline` build, without wasm SIMD,
is slower warm on both, and is listed so the difference is on the record. On the 1 MP image the margin
is about 8%; [heic-rs.avarok.net](https://heic-rs.avarok.net) runs the same race on your device.

## What parallelism bought

Same harness, same corpus, `DecodeOptions::threads` set to `Some(1)` against the default pool.
`Some(1)` is the serial code itself, not a one-worker pool, so this is also what a build without the
`parallel` feature does.

| file | serial | pooled | speed-up | tiles |
|---|---|---|---|---|
| `flat-64.heic` | 0.023 ms | 0.023 ms | 1.0x | 1 |
| `gradient-512.heic` | 1.44 ms | 1.46 ms | 1.0x | 1 |
| `checker-1024.heic` | 9.76 ms | 2.67 ms | 3.7x | 4 |
| `photo-2048.heic` | 17.00 ms | 1.83 ms | 9.3x | 12 |

Tiles are the whole story for a grid, and the speed-up is bounded by how many there are: four tiles
give 3.7x, twelve give 9.3x. A single-tile image has nothing to spread and lands within noise of
serial either way, which is the correct outcome — the feature must not cost anything when it cannot
help.

Colour conversion parallelises separately, and on its own is worth this (`color_threads` in
`benches/decode.rs`, 4:2:0 to RGB8):

| size | serial | pooled | speed-up | pooled in a decode? |
|---|---|---|---|---|
| 512x512 | 189 us | 78.4 us | 2.4x | **no** — below the floor |
| 1024x1024 | 739 us | 151 us | 4.9x | yes |
| 2048x1536 | 2.219 ms | 343 us | 6.5x | yes |
| 4032x3024 | 8.488 ms | 1.133 ms | 7.5x | yes |

**The 512x512 row is why there is a floor at all, and it is the one number on this page that has to
be read with its last column.** Measured on its own, with a pool that is already awake, spreading a
512x512 conversion is worth 2.4x. Measured inside a real decode of a single-tile picture, it *loses*
90 to 150 microseconds: the workers have slept through the entire codec run, and waking them costs
more than the conversion saves. So colour below 768x768 runs serial by design, and this row records
a speed-up the decoder deliberately declines to take. The earlier version of this table did not have
that column and implied the opposite.

In a whole-file decode colour is a smaller slice than it looks even above the floor: `sample` puts
it at about 11% of a 64x64 decode and 7% of `gradient-512.heic`. It is worth having anyway — it is
the whole of the win on a decode-once, convert-many workload.

`DecodeOptions::threads` is the knob: `None` for rayon's pool (or the pool you are already inside),
`Some(1)` for this thread, `Some(n)` for a private pool of `n`. A private pool built inside a pool of
your own is a *nested* pool and the two will oversubscribe the machine; pass `None` there.

## Container and compositing

```
cargo bench
```

**Machine as above**, criterion's median of its default measurement window. Every number on this page
was measured there; nothing is extrapolated.

| group | case | median |
|---|---|---|
| `container_parse` | `flat-64.heic` (single item) | 544 ns |
| `container_parse` | `checker-1024.heic` (2x2 grid) | 870 ns |
| `container_parse` | `photo-2048.heic` (3x4 grid, 13 items) | 1.47 us |
| `grid_compose` | 2x2 tiles into 1024x1024 | 89.6 us |
| `grid_compose` | 3x4 tiles into 2048x1536 | 348 us |
| `grid_compose` | 6x8 tiles into 4032x3024 (the iPhone shape) | 2.71 ms |

Reading the container is free: under two microseconds for a thirteen-item file, so probing a
directory of photographs costs nothing.

`grid_compose` is measured but **a decode no longer calls it.** Composing meant allocating a canvas
the size of the whole picture, zeroing it, page-faulting it in, blitting every tile into it, and
then having the colour pass read it straight back out — 256 microseconds and 14 megabytes on
`photo-2048.heic`, for an intermediate nobody wanted. The decoder now reads tiles in place through
`grid::Mosaic`, which answers "row *y*" by copying the segments it needs into a band's scratch
inside the parallel work, so the canvas never exists: allocation for that picture fell from 49.2 to
39.8 MB and the pooled decode by 14%. `compose` remains for the alpha plane and the public API, it
is still the single definition of what a row of a grid contains, and `tests/mosaic.rs` pins the two
to each other byte for byte on an overhanging grid.

## Colour conversion

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/bench-color-dark.svg">
  <img src="../assets/bench-color.svg" alt="Colour conversion before and after the fused fixed-point rewrite: 2048x1536 to RGB8 went from 21.97 ms to 2.24 ms, 9.8x" width="100%">
</picture>

The colour step was the slow part of this crate and is no longer. It used to materialise two
full-resolution chroma planes and then run a scalar `f32` matrix with a bounds-checked index per
sample; it now expands chroma one row at a time into a reused pair of row buffers and applies an
integer fixed-point matrix through one loop per pixel layout. `color_convert` covers every size,
sampling, depth and layout, **on one thread** — the pooled numbers are in
[what parallelism bought](#what-parallelism-bought) above, and the two are kept apart so this table
stays comparable with the one it replaced:

| case | before | after | after, Mpx/s |
|---|---|---|---|
| 512x512 4:2:0 8-bit Rgb8 | 1.83 ms | **193 us** | 1361 |
| 512x512 4:2:0 8-bit Rgba8 | 1.99 ms | **199 us** | 1316 |
| 512x512 4:2:0 8-bit Gray8 | - | **37.9 us** | 6925 |
| 512x512 4:4:4 8-bit Rgb8 | - | **175 us** | 1498 |
| 512x512 4:2:0 10-bit Rgb8 | - | **193 us** | 1359 |
| 512x512 4:2:0 8-bit Rgb16 | 1.84 ms | **198 us** | 1321 |
| 2048x1536 4:2:0 8-bit Rgb8 | 21.97 ms | **2.240 ms** | 1405 |
| 2048x1536 4:2:0 8-bit Rgba8 | 23.23 ms | **2.345 ms** | 1342 |
| 2048x1536 4:2:0 8-bit Gray8 | - | **453 us** | 6938 |
| 2048x1536 4:4:4 8-bit Rgb8 | - | **2.114 ms** | 1488 |
| 2048x1536 4:2:0 10-bit Rgb8 | - | **2.273 ms** | 1384 |
| 2048x1536 4:2:0 8-bit Rgb16 | 21.98 ms | **2.381 ms** | 1321 |
| 4032x3024 4:2:0 8-bit Rgb8 | - | **8.622 ms** | 1414 |
| 4032x3024 4:2:0 8-bit Rgba8 | - | **9.644 ms** | 1264 |
| 4032x3024 4:2:0 8-bit Gray8 | - | **1.762 ms** | 6921 |
| 4032x3024 4:4:4 8-bit Rgb8 | - | **8.322 ms** | 1465 |

A dash means the case did not exist before; the six that have a before are the six the old
`color_convert` group measured, at the same size, sampling, depth and layout.
Nothing got slower. 2048x1536 to Rgb8 went from 22.0 ms to 2.24 ms, **9.8x**, from 143 megapixels
per second to 1.41 gigapixels, and to 9.2 gigapixels on the pool. It is now under 2% of a tiled
decode rather than several times the whole budget.

**What is left.** The remaining cost is the interleaved narrow store. Grey output, which writes one
byte per pixel, runs at 6.9 Gpx/s — five times the RGB rate — on exactly the same matrix, so the
matrix is not what the RGB cases are waiting for; the three- and four-byte interleaved writes are.
Removing that would mean hand-written NEON and SSE with `unsafe` (or `core::arch` intrinsics, which
are `unsafe` to call), and `#![forbid(unsafe_code)]` is a promise this crate keeps. Portable SIMD
would remove it safely, and is nightly-only today; when `std::simd` stabilises, the kernels in
`src/color/kernel.rs` are where it goes.

The conversion is fixed point, and says so: every channel is within **one least significant bit** of
the same conversion in `f32`. `tests/color_fixed.rs` holds a float reference and asserts that bound
over a randomised sweep of 600 combinations of depth, range, matrix, chroma sampling and layout,
including odd widths and heights so the edge clamps are exercised.

