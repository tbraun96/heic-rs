# Browser benchmark: heic-rs (wasm) against libheif-js

Does heic-rs compiled to WebAssembly beat what web developers use today to decode HEIC in a
browser? That is libheif compiled to wasm, and the most-downloaded package of it is
[libheif-js](https://www.npmjs.com/package/libheif-js) (5,360,107 downloads in the week of
2026-11-22 to 2026-11-28; heic-decode's 4.2 M and heic-convert's 2.3 M wrap it, heic2any's 1.9 M
bundles its own older build). The pinned version, its integrity hash and the download count live
in [`demo/competitor.json`](../../demo/competitor.json).

## Results

`results.jsonl` holds every measurement (one JSON object per line). The table is printed from it
by `node bench/browser/summary.mjs`:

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

- **Cold**: from `new Worker()` to the first decoded pixels: worker start, the decoder's download
  (served `Cache-Control: no-store`, so every cold run downloads and compiles it again),
  compile, start-up and one decode.
- **Warm decode**: HEIC bytes in, RGBA8 pixels in JavaScript memory out, in a worker that has
  decoded before. One warm-up discarded, then nine runs.
- **Payload**: what the browser downloads for the decoder (JS + wasm + the worker), raw and gzip -9.
- **PSNR**: over RGB between the two decoders' outputs. Both decode checker-1024 to the same bytes.

**Verdict.** With the `simd` build, the one the site serves, heic-rs is faster warm on both images
(4.4 against 4.8 ms on the 1 MP image, 24.2 against 34.7 ms on the 12-tile one) and cold on both,
with a payload a seventh the size. The `baseline` build, without wasm SIMD, is slower warm on both
(6.3 against 5.1 ms, 36.0 against 35.5 ms) and is not what the site ships; it is here so the gain
from SIMD is on the record. The small-image margin is about 8%: on another device the order may
differ, which is what the live demo is for.

## Method

- Chromium (Playwright 1.59.1's build, pinned in `demo/package.json`) headless, one page per image, each decoder in its own module
  Web Worker, the same file bytes posted to both. Decoders run one at a time in random order
  (Fisher-Yates per round), nine rounds cold, then nine warm. The page and workers are the site's
  live demo code: [`demo/lib/runner.mjs`](../../demo/lib/runner.mjs),
  [`demo/worker-heic-rs.mjs`](../../demo/worker-heic-rs.mjs),
  [`demo/worker-libheif.mjs`](../../demo/worker-libheif.mjs).
- libheif-js is served unmodified (`libheif-wasm/libheif-bundle.mjs`, the ES module its README
  recommends for browsers) and called through its documented API: `HeifDecoder.decode()` then
  `image.display()` into RGBA. heic-rs is `wasm/` built by `wasm/build.sh`, decoding to RGBA8.
- Images: `tests/fixtures/checker-1024.heic` (1024×1024, a 2×2 grid) and
  `tests/fixtures/photo-2048.heic` (2048×1536, a 3×4 grid of 512×512 tiles, a synthetic field of
  sinusoids, not a photograph). Both are generated; see [`tests/fixtures/README.md`](../../tests/fixtures/README.md).

## Hardware

Apple M3 Max (12 performance + 4 efficiency cores), 64 GB, macOS 27.2, Chromium 147.0.7727.15,
rustc 1.100.0, wasm-bindgen 0.2.129, binaryen wasm-opt -O3. Mains power, nothing else heavy
running (load average about 3).

## Re-running

```sh
wasm/build.sh simd                              # or baseline
node demo/fetch-competitor.mjs /tmp/competitor  # npm tarball, integrity-checked
npm ci --prefix demo                            # pinned Playwright
node bench/browser/run.mjs /tmp/competitor 9
node bench/browser/summary.mjs
```

`run.mjs` appends to `results.jsonl`; each run carries its `runId`, browser and CPU.

## One build against another

`compare.mjs` puts any number of decoders side by side on directories of pictures, in Chromium,
WebKit and Firefox. It decodes every picture in Node too, and states which build gave other pixels in
which browser; the last build named must give none:

```sh
FIREFOX=/path/to/firefox node bench/browser/compare.mjs 5 chromium,webkit,firefox \
  libheif-js=/tmp/competitor base=/path/to/other/wasm/pkg head=wasm/pkg -- pictures=/path/to/pictures
```

The [Bench workflow](../../.github/workflows/bench.yml) runs it on every pull request that changes
the decoder, with the base branch as the other build, and states the result in the run's summary.

`pixels.mjs` measures nothing: it asks whether a build gives the native decoder's pixels for every
picture in every browser, also after the browser has compiled the decoder with its optimising
compiler. CI runs it on the test pictures:

```sh
cargo run --release --example digest -- tests/fixtures/*.heic > expected.txt
FIREFOX=/path/to/firefox node bench/browser/pixels.mjs wasm/pkg 10 chromium,webkit,firefox < expected.txt
```
