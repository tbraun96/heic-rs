# Encoder benchmark

How fast heic-rs encodes HEIC, against every pure-Rust HEIC or HEVC encoder that works, and
against libheif with x265 for context. The numbers here and in the top-level README come from
[`results.jsonl`](results.jsonl); [`summary.py`](summary.py) prints these tables from it, and CI
fails if a table stops agreeing with it.

<!-- encode-machine:start -->
Measured on a GitHub runner (Intel(R) Xeon(R) 6975P-C, 4 threads, Ubuntu 26.04.1 LTS, rustc 1.101.0), run 2027-01-01T06:27:02Z.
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

The repository's synthetic photo, gradient and checkerboard:

| Encoder | Configuration | Total time | MP/s | vs heic-rs | Total size | Size vs heic-rs | Exact |
|---|---|---:|---:|---:|---:|---:|---:|
| heifer 1.12.1 | Lossless, Fast | 87.6 ms | 50.9 | 1.3x faster | 1.90 MB | 0.736 | 3/3 |
| heifer 1.12.1 | Lossless, Medium | 111 ms | 40.0 | 1.0x faster | 1.90 MB | 0.736 | 3/3 |
| heic-rs 0.2.2 | lossless | 116 ms | 38.4 | 1.0x | 2.58 MB | 1.000 | 3/3 |
| heifer 1.12.1 | Lossless, Fast, 1 thread | 214 ms | 20.8 | 1.8x slower | 1.90 MB | 0.736 | 3/3 |
| heic-rs 0.2.2 | lossless, 1 thread | 317 ms | 14.0 | 2.7x slower | 2.58 MB | 1.000 | 3/3 |
| oxideav-heif 0.0.18 | pcm (uncompressed) | 329 ms | 13.6 | 2.8x slower | 14.22 MB | 5.504 | 3/3 |
| libheif + x265 1.21.2 / 4.1+1-1d117be | lossless 4:4:4, matrix 0, preset ultrafast | 546 ms | 8.2 | 4.7x slower | 3.35 MB | 1.298 | 3/3 |
| hpvca 0.2.6 | lossless 4:4:4, Fast | 1,125 ms | 4.0 | 9.7x slower | 2.59 MB | 1.003 | 3/3 |
| still265 0.6.2 | RGB 4:4:4 qp0, Fast (near-lossless) | 1,245 ms | 3.6 | 10.7x slower | 2.19 MB | 0.846 | 1/3 |
| libheif + x265 1.21.2 / 4.1+1-1d117be | lossless 4:4:4, matrix 0, preset slow (libheif's default) | 1,485 ms | 3.0 | 12.8x slower | 2.49 MB | 0.965 | 3/3 |
| jflib-img-heif 0.2.3 | IOF_LOSSLESS | 1,675 ms | 2.7 | 14.4x slower | 3.11 MB | 1.203 | 3/3 |
<!-- encode-lossless:end -->

## Lossy

<!-- encode-lossy:start -->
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

Quality 30 (QP 36 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.2 | q30 | 372 ms | 1.0x | 443 KB | 30.43 dB |
| heifer 1.12.1 | 4:2:0 q30, Fast | 449 ms | 1.2x slower | 45 KB | 23.88 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q30, preset ultrafast | 561 ms | 1.5x slower | 675 KB | 32.74 dB |
| heic-rs 0.2.2 | q30, 1 thread | 857 ms | 2.3x slower | 443 KB | 30.43 dB |
| heifer 1.12.1 | 4:2:0 q30, Fast, 1 thread | 1,047 ms | 2.8x slower | 45 KB | 23.88 dB |
| heifer 1.12.1 | 4:2:0 q30, Medium | 1,157 ms | 3.1x slower | 42 KB | 23.78 dB |
| hpvca 0.2.6 | 4:2:0 q30, Fast | 1,978 ms | 5.3x slower | 220 KB | 28.34 dB |
| nanocodec 0.18.0 | qp36 | 2,013 ms | 5.4x slower | 1,122 KB | 35.91 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q30, preset slow (libheif's default) | 2,779 ms | 7.5x slower | 435 KB | 31.37 dB |
| still265 0.6.2 | qp36, Fast | 2,916 ms | 7.8x slower | 375 KB | 30.50 dB |
| effectcraft-hevcenc 0.9.2 | constant qp36 | 3,419 ms | 9.2x slower | 390 KB | 30.64 dB |
| jflib-img-heif 0.2.3 | 4:2:0 q30 | 3,871 ms | 10.4x slower | 359 KB | 30.14 dB |
| oxideav-heif 0.0.18 | qp36 | 4,267 ms | 11.5x slower | 416 KB | 30.32 dB |
| zvidlib-hevc-encoder 0.5.1026 | qp36, RGBA in | 5,971 ms | 16.0x slower | 379 KB | 29.87 dB |

Quality 50 (QP 26 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.2 | q50 | 424 ms | 1.0x | 1,329 KB | 36.07 dB |
| heifer 1.12.1 | 4:2:0 q50, Fast | 563 ms | 1.3x slower | 227 KB | 28.49 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q50, preset ultrafast | 724 ms | 1.7x slower | 1,859 KB | 38.36 dB |
| heic-rs 0.2.2 | q50, 1 thread | 971 ms | 2.3x slower | 1,329 KB | 36.07 dB |
| heifer 1.12.1 | 4:2:0 q50, Fast, 1 thread | 1,356 ms | 3.2x slower | 227 KB | 28.49 dB |
| heifer 1.12.1 | 4:2:0 q50, Medium | 1,607 ms | 3.8x slower | 223 KB | 28.42 dB |
| hpvca 0.2.6 | 4:2:0 q50, Fast | 2,614 ms | 6.2x slower | 573 KB | 32.03 dB |
| nanocodec 0.18.0 | qp26 | 3,329 ms | 7.8x slower | 2,820 KB | 40.72 dB |
| still265 0.6.2 | qp26, Fast | 3,696 ms | 8.7x slower | 1,214 KB | 36.29 dB |
| jflib-img-heif 0.2.3 | 4:2:0 q50 | 4,344 ms | 10.2x slower | 845 KB | 33.94 dB |
| effectcraft-hevcenc 0.9.2 | constant qp26 | 4,429 ms | 10.4x slower | 1,210 KB | 36.09 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q50, preset slow (libheif's default) | 4,495 ms | 10.6x slower | 1,438 KB | 37.37 dB |
| oxideav-heif 0.0.18 | qp26 | 4,637 ms | 10.9x slower | 1,280 KB | 35.92 dB |
| zvidlib-hevc-encoder 0.5.1026 | qp26, RGBA in | 6,746 ms | 15.9x slower | 1,236 KB | 35.40 dB |

Quality 70 (QP 15 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.2 | q70 | 495 ms | 1.0x | 3,358 KB | 41.50 dB |
| heifer 1.12.1 | 4:2:0 q70, Fast | 848 ms | 1.7x slower | 1,098 KB | 35.54 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q70, preset ultrafast | 924 ms | 1.9x slower | 4,064 KB | 42.49 dB |
| heifer 1.12.1 | 4:2:0 q70, Medium | 1,084 ms | 2.2x slower | 1,088 KB | 35.39 dB |
| heic-rs 0.2.2 | q70, 1 thread | 1,119 ms | 2.3x slower | 3,358 KB | 41.50 dB |
| heifer 1.12.1 | 4:2:0 q70, Fast, 1 thread | 2,094 ms | 4.2x slower | 1,098 KB | 35.54 dB |
| hpvca 0.2.6 | 4:2:0 q70, Fast | 3,431 ms | 6.9x slower | 1,301 KB | 36.30 dB |
| nanocodec 0.18.0 | qp15 | 4,390 ms | 8.9x slower | 6,179 KB | 43.58 dB |
| still265 0.6.2 | qp15, Fast | 4,696 ms | 9.5x slower | 3,184 KB | 41.47 dB |
| jflib-img-heif 0.2.3 | 4:2:0 q70 | 4,896 ms | 9.9x slower | 1,675 KB | 37.79 dB |
| oxideav-heif 0.0.18 | qp15 | 5,133 ms | 10.4x slower | 3,276 KB | 41.21 dB |
| effectcraft-hevcenc 0.9.2 | constant qp15 | 5,707 ms | 11.5x slower | 3,151 KB | 41.14 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q70, preset slow (libheif's default) | 6,528 ms | 13.2x slower | 3,607 KB | 42.19 dB |
| zvidlib-hevc-encoder 0.5.1026 | qp15, RGBA in | 8,032 ms | 16.2x slower | 3,204 KB | 40.49 dB |

Quality 90 (QP 5 for encoders that take a QP), Kodak suite:

| Encoder | Configuration | Total time | vs heic-rs | Total size | Mean RGB PSNR |
|---|---|---:|---:|---:|---:|
| heic-rs 0.2.2 | q90 | 538 ms | 1.0x | 6,252 KB | 43.90 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q90, preset ultrafast | 1,097 ms | 2.0x slower | 7,189 KB | 44.32 dB |
| heic-rs 0.2.2 | q90, 1 thread | 1,219 ms | 2.3x slower | 6,252 KB | 43.90 dB |
| heifer 1.12.1 | 4:2:0 q90, Fast | 1,245 ms | 2.3x slower | 3,356 KB | 41.59 dB |
| heifer 1.12.1 | 4:2:0 q90, Medium | 1,565 ms | 2.9x slower | 3,316 KB | 41.43 dB |
| heifer 1.12.1 | 4:2:0 q90, Fast, 1 thread | 3,125 ms | 5.8x slower | 3,356 KB | 41.59 dB |
| hpvca 0.2.6 | 4:2:0 q90, Fast | 4,367 ms | 8.1x slower | 2,626 KB | 40.23 dB |
| nanocodec 0.18.0 | qp5 | 4,476 ms | 8.3x slower | 7,672 KB | 43.97 dB |
| still265 0.6.2 | qp5, Fast | 5,535 ms | 10.3x slower | 6,149 KB | 43.67 dB |
| oxideav-heif 0.0.18 | qp5 | 5,617 ms | 10.4x slower | 6,238 KB | 43.65 dB |
| jflib-img-heif 0.2.3 | 4:2:0 q90 | 5,671 ms | 10.5x slower | 3,002 KB | 40.94 dB |
| effectcraft-hevcenc 0.9.2 | constant qp5 | 6,624 ms | 12.3x slower | 6,016 KB | 43.41 dB |
| libheif + x265 1.21.2 / 4.1+1-1d117be | 4:2:0 q90, preset slow (libheif's default) | 7,663 ms | 14.2x slower | 6,599 KB | 44.28 dB |
| zvidlib-hevc-encoder 0.5.1026 | qp5, RGBA in | 9,362 ms | 17.4x slower | 6,084 KB | 42.81 dB |
<!-- encode-lossy:end -->

## Reading the tables

- heic-rs codes lossless pictures with `cu_transquant_bypass_flag` on 8×8 coding units of four
  4×4 blocks, each block's intra mode chosen by SAD from six (planar, DC and four directions); and
  lossy pictures with one 16×16 or four 8×8 coding units per 16×16 tree block, chosen by rate and
  distortion, each mode chosen by SATD from seven plus the most probable modes, and no RDOQ. It is built for speed;
  x265 at its default preset searches far more and makes smaller files, which the size columns show.
- heifer's lossless files are smaller, and written sooner: they use cross-component prediction, which
  heic-rs does not have.
- A picture is cut into slices of 128 rows, coded independently, and a large image into a grid of
  512×512 tiles, so heic-rs uses every core even on one Kodak image. The split depends only on the
  image size, never on the thread count, so the output is identical however many threads run.
