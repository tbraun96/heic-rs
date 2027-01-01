# Encoder benchmark

How fast heic-rs encodes HEIC, against every pure-Rust HEIC or HEVC encoder that works, and
against libheif with x265 for context. The numbers here and in the top-level README come from
[`results.jsonl`](results.jsonl); [`summary.py`](summary.py) prints these tables from it, and CI
fails if a table stops agreeing with it.

<!-- encode-machine:start -->
Measured on Apple M3 Max, 16 cores, 64 GB, macOS 27.2, rustc 1.100.1, run 2026-12-22T14:48:55Z.
<!-- encode-machine:end -->

## Method

- **Corpus.** The Kodak Lossless True Color Image Suite (24 photographs, 768×512 or 512×768,
  fetched at bench time by [`fetch-corpus.sh`](fetch-corpus.sh) and never committed), and the
  repository's three synthetic references: a 2048×1536 photo-like image, a 512×512 gradient and a
  1024×1024 checkerboard.
- **What is timed.** 8-bit RGB pixels in memory to a complete file (or a raw HEVC stream, for the
  encoders that write one) in memory. No disk, no PNG decoding. Encoders that want planar 4:2:0
  input get it converted before the clock starts, which flatters them.
- **Rounds.** Each image: one warm-up per encoder, whose output is decoded and scored and whose time
  is discarded; then five rounds, every encoder once per round, the order rotated each round so that
  whatever else the machine was doing falls on all of them alike. The time reported is the median
  of the five.
- **Scoring.** Every output is decoded back: by heic-rs for HEIC files (and heifer for its own
  lossless files, which use cross-component prediction, a tool heic-rs refuses; libde265 1.1.3 gives
  the same exact pixels for all of them), by heic-rs's HEVC decoder for raw streams. "Exact" means the decoded
  RGB equals the source byte for byte. PSNR is over RGB.
- **Quality.** Lossy encoders get the same nominal quality; those that take a QP get the QP that
  heic-rs's quality maps to, `round(51 * (100 - q) / 100)`. Nominal qualities do not mean the same
  thing across encoders, so the tables give size and PSNR beside time: compare the operating points,
  not only the clocks.
- **Threads.** Each encoder's default, which for every one that has a choice is all cores; heic-rs
  and heifer are also run on one thread.
- **Reproduce.** `MACHINE="..." ./run.sh` (needs `brew install libheif` for the x265 rows; the
  still265 rows are behind the `copyleft` feature, built but never linked into heic-rs).

## Who was measured

A survey of crates.io and GitHub in December 2026 for anything that writes HEIC or HEVC in Rust:

| Crate | Licence | Writes | Lossless | Measured |
|---|---|---|---|---|
| heifer 1.12.1 | MIT OR Apache-2.0 | HEIC | yes, exact | yes |
| hpvca 0.2.6 | BSD-3-Clause OR Apache-2.0 | HEIC | yes, exact | yes |
| jflib-img-heif 0.2.3 | MIT OR Apache-2.0 | HEIC | yes, exact | yes |
| oxideav-heif 0.0.18 | MIT | HEIC | PCM only (uncompressed) | yes |
| effectcraft-hevcenc 0.9.2 | see crate | raw HEVC | no | yes, lossy |
| nanocodec 0.18.0 | BSD-3-Clause | raw HEVC | no | yes, lossy |
| zvidlib-hevc-encoder 0.5.1026 | MIT | raw HEVC | PCM only | yes, lossy |
| still265 0.6.2 | GPL-2.0-or-later | HEIC | no (RGB 4:4:4 at QP 0 is near-lossless) | yes, black box |
| threers-codec 0.1.8 | MIT | raw HEVC | PCM only | no: no compressed mode |
| libheif 1.21.2 + x265 4.1 | LGPL-3.0 + GPL-2.0 (C/C++) | HEIC | yes, exact with matrix 0 | yes, for context |

Also looked at and not measured, because they do not encode: imagia, vidr, gamut-heic, `heif`
0.1.0, and several decoders. `libheif-rs`, `libheif-sys`, `heif-rs` and `heif-dl` are bindings to
libheif, which is measured directly.

## Lossless

<!-- encode-lossless:start -->
Kodak suite, 24 images:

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

The repository's synthetic photo, gradient and checkerboard:

| Encoder | Configuration | Total time | MP/s | vs heic-rs | Total size | Size vs heic-rs | Exact |
|---|---|---:|---:|---:|---:|---:|---:|
| heic-rs 0.2.0 | lossless | 23.7 ms | 188.3 | 1.0x | 2.58 MB | 1.000 | 3/3 |
| libheif + x265 1.23.7 / 4.4 | lossless 4:4:4, matrix 0, preset ultrafast | 222 ms | 20.1 | 9.4x slower | 3.35 MB | 1.298 | 3/3 |
| heic-rs 0.2.0 | lossless, 1 thread | 226 ms | 19.7 | 9.5x slower | 2.58 MB | 1.000 | 3/3 |
| oxideav-heif 0.0.16 | pcm (uncompressed) | 334 ms | 13.3 | 14.1x slower | 14.22 MB | 5.504 | 3/3 |
| heifer 1.9.0 | Lossless, Fast | 427 ms | 10.4 | 18.0x slower | 2.53 MB | 0.978 | 3/3 |
| still265 0.6.1 | RGB 4:4:4 qp0, Fast (near-lossless) | 459 ms | 9.7 | 19.4x slower | 2.22 MB | 0.860 | 1/3 |
| jflib-img-heif 0.2.2 | IOF_LOSSLESS | 561 ms | 7.9 | 23.7x slower | 3.11 MB | 1.203 | 3/3 |
| libheif + x265 1.23.7 / 4.4 | lossless 4:4:4, matrix 0, preset slow (libheif's default) | 632 ms | 7.1 | 26.7x slower | 2.49 MB | 0.965 | 3/3 |
| hpvca 0.2.4 | lossless 4:4:4, Fast | 770 ms | 5.8 | 32.6x slower | 2.59 MB | 1.003 | 3/3 |
| heifer 1.9.0 | Lossless, Medium | 916 ms | 4.9 | 38.7x slower | 2.40 MB | 0.929 | 3/3 |
| heifer 1.9.0 | Lossless, Fast, 1 thread | 2,064 ms | 2.2 | 87.2x slower | 2.53 MB | 0.978 | 3/3 |
<!-- encode-lossless:end -->

## Lossy

<!-- encode-lossy:start -->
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

Quality 30 (QP 36 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.0 | q30 | 94.0 ms | 1.0x | 443 KB | 30.43 dB |
| heifer 1.9.0 | 4:2:0 q30, Fast | 385 ms | 4.1x slower | 52 KB | 24.20 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q30, preset ultrafast | 442 ms | 4.7x slower | 675 KB | 32.74 dB |
| heic-rs 0.2.0 | q30, 1 thread | 507 ms | 5.4x slower | 443 KB | 30.43 dB |
| heifer 1.9.0 | 4:2:0 q30, Medium | 671 ms | 7.1x slower | 46 KB | 24.08 dB |
| heifer 1.9.0 | 4:2:0 q30, Fast, 1 thread | 750 ms | 8.0x slower | 52 KB | 24.20 dB |
| nanocodec 0.13.1 | qp36 | 1,262 ms | 13.4x slower | 1,107 KB | 35.83 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q30, preset slow (libheif's default) | 1,413 ms | 15.0x slower | 435 KB | 31.37 dB |
| still265 0.6.1 | qp36, Fast | 1,808 ms | 19.2x slower | 383 KB | 30.03 dB |
| hpvca 0.2.4 | 4:2:0 q30, Fast | 1,995 ms | 21.2x slower | 220 KB | 28.34 dB |
| effectcraft-hevcenc 0.9.2 | constant qp36 | 2,177 ms | 23.2x slower | 390 KB | 30.64 dB |
| jflib-img-heif 0.2.2 | 4:2:0 q30 | 2,643 ms | 28.1x slower | 359 KB | 30.14 dB |
| oxideav-heif 0.0.16 | qp36 | 3,162 ms | 33.6x slower | 416 KB | 30.32 dB |
| zvidlib-hevc-encoder 0.5.1015 | qp36, RGBA in | 5,268 ms | 56.0x slower | 379 KB | 29.87 dB |

Quality 50 (QP 26 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.0 | q50 | 117 ms | 1.0x | 1,329 KB | 36.07 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q50, preset ultrafast | 590 ms | 5.0x slower | 1,859 KB | 38.36 dB |
| heic-rs 0.2.0 | q50, 1 thread | 616 ms | 5.3x slower | 1,329 KB | 36.07 dB |
| heifer 1.9.0 | 4:2:0 q50, Fast | 727 ms | 6.2x slower | 278 KB | 29.25 dB |
| heifer 1.9.0 | 4:2:0 q50, Medium | 1,310 ms | 11.2x slower | 264 KB | 29.28 dB |
| heifer 1.9.0 | 4:2:0 q50, Fast, 1 thread | 1,727 ms | 14.7x slower | 278 KB | 29.25 dB |
| nanocodec 0.13.1 | qp26 | 2,164 ms | 18.5x slower | 2,764 KB | 40.67 dB |
| still265 0.6.1 | qp26, Fast | 2,167 ms | 18.5x slower | 1,244 KB | 35.95 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q50, preset slow (libheif's default) | 2,356 ms | 20.1x slower | 1,438 KB | 37.37 dB |
| effectcraft-hevcenc 0.9.2 | constant qp26 | 2,953 ms | 25.2x slower | 1,210 KB | 36.09 dB |
| hpvca 0.2.4 | 4:2:0 q50, Fast | 3,028 ms | 25.8x slower | 573 KB | 32.03 dB |
| jflib-img-heif 0.2.2 | 4:2:0 q50 | 3,099 ms | 26.4x slower | 845 KB | 33.94 dB |
| oxideav-heif 0.0.16 | qp26 | 3,567 ms | 30.4x slower | 1,280 KB | 35.92 dB |
| zvidlib-hevc-encoder 0.5.1015 | qp26, RGBA in | 6,091 ms | 52.0x slower | 1,236 KB | 35.40 dB |

Quality 70 (QP 15 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.0 | q70 | 192 ms | 1.0x | 3,358 KB | 41.50 dB |
| heic-rs 0.2.0 | q70, 1 thread | 965 ms | 5.0x slower | 3,358 KB | 41.50 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q70, preset ultrafast | 966 ms | 5.0x slower | 4,064 KB | 42.49 dB |
| heifer 1.9.0 | 4:2:0 q70, Fast | 1,280 ms | 6.7x slower | 1,188 KB | 35.99 dB |
| heifer 1.9.0 | 4:2:0 q70, Fast, 1 thread | 2,986 ms | 15.6x slower | 1,188 KB | 35.99 dB |
| heifer 1.9.0 | 4:2:0 q70, Medium | 3,155 ms | 16.4x slower | 1,181 KB | 36.36 dB |
| still265 0.6.1 | qp15, Fast | 3,269 ms | 17.0x slower | 3,232 KB | 41.33 dB |
| nanocodec 0.13.1 | qp15 | 3,408 ms | 17.8x slower | 6,086 KB | 43.51 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q70, preset slow (libheif's default) | 4,474 ms | 23.3x slower | 3,607 KB | 42.19 dB |
| jflib-img-heif 0.2.2 | 4:2:0 q70 | 4,552 ms | 23.7x slower | 1,675 KB | 37.79 dB |
| effectcraft-hevcenc 0.9.2 | constant qp15 | 4,584 ms | 23.9x slower | 3,151 KB | 41.14 dB |
| oxideav-heif 0.0.16 | qp15 | 4,762 ms | 24.8x slower | 3,276 KB | 41.21 dB |
| hpvca 0.2.4 | 4:2:0 q70, Fast | 5,675 ms | 29.6x slower | 1,301 KB | 36.30 dB |
| zvidlib-hevc-encoder 0.5.1015 | qp15, RGBA in | 8,500 ms | 44.3x slower | 3,204 KB | 40.49 dB |

Quality 90 (QP 5 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.0 | q90 | 167 ms | 1.0x | 6,252 KB | 43.90 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q90, preset ultrafast | 858 ms | 5.1x slower | 7,189 KB | 44.32 dB |
| heic-rs 0.2.0 | q90, 1 thread | 858 ms | 5.1x slower | 6,252 KB | 43.90 dB |
| heifer 1.9.0 | 4:2:0 q90, Fast | 1,495 ms | 9.0x slower | 3,474 KB | 41.74 dB |
| nanocodec 0.13.1 | qp5 | 2,974 ms | 17.9x slower | 7,672 KB | 43.97 dB |
| still265 0.6.1 | qp5, Fast | 3,025 ms | 18.2x slower | 6,171 KB | 43.64 dB |
| heifer 1.9.0 | 4:2:0 q90, Fast, 1 thread | 3,516 ms | 21.1x slower | 3,474 KB | 41.74 dB |
| libheif + x265 1.23.7 / 4.4 | 4:2:0 q90, preset slow (libheif's default) | 4,016 ms | 24.1x slower | 6,599 KB | 44.28 dB |
| jflib-img-heif 0.2.2 | 4:2:0 q90 | 4,050 ms | 24.3x slower | 3,002 KB | 40.94 dB |
| oxideav-heif 0.0.16 | qp5 | 4,421 ms | 26.5x slower | 6,238 KB | 43.65 dB |
| effectcraft-hevcenc 0.9.2 | constant qp5 | 4,617 ms | 27.7x slower | 6,016 KB | 43.41 dB |
| heifer 1.9.0 | 4:2:0 q90, Medium | 4,782 ms | 28.7x slower | 3,535 KB | 42.04 dB |
| hpvca 0.2.4 | 4:2:0 q90, Fast | 5,804 ms | 34.8x slower | 2,626 KB | 40.18 dB |
| zvidlib-hevc-encoder 0.5.1015 | qp5, RGBA in | 8,334 ms | 50.0x slower | 6,084 KB | 42.81 dB |
<!-- encode-lossy:end -->

## Reading the tables

- heic-rs codes lossless pictures with `cu_transquant_bypass_flag` on 8×8 coding units of four
  4×4 blocks, each block's intra mode chosen by SAD from six (planar, DC and four directions); and
  lossy pictures with one 16×16 or four 8×8 coding units per 16×16 tree block, chosen by rate and
  distortion, each mode chosen by SATD from seven plus the most probable modes, and no RDOQ. It is built for speed; x265 at its default preset searches far more and makes smaller
  files, which the size columns show.
- A picture is cut into slices of 128 rows, coded independently, and a large image into a grid of
  512×512 tiles, so heic-rs uses every core even on one Kodak image. The split depends only on the
  image size, never on the thread count, so the output is identical however many threads run.
