// Do both decoders decode every picture of ride.pack correctly? Each is compared with FFmpeg's
// HEVC decoder, which shares no code with either, in the file's own BT.601 full range:
//   heic-rs     with HEVC's in-loop filters (deblocking and SAO) as the standard asks. Its chroma
//               is interpolated, so luma is what can be compared, where no channel is clipped.
//   libheif-js  with the filters skipped, which is how that build decodes, and chroma repeated.
// Fails when heic-rs's luma is further off than rounding (0.5) or libheif-js's RGB by more than 1.
// Usage, after demo/prepare.sh, with ffmpeg: node demo/ride/check.mjs
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { splitPack } from '../lib/pack.mjs';
import { psnrRgb } from '../lib/stats.mjs';

const build = new URL('../.build/', import.meta.url);
const { default: init, decode } = await import(new URL('heic_rs_wasm.js', build));
await init({ module_or_path: readFileSync(new URL('heic_rs_wasm_bg.wasm', build)) });
const { default: bundle } = await import(new URL('libheif-bundle.mjs', build));
const lib = typeof bundle === 'function' ? await bundle() : bundle;

async function libheif(bytes) {
  const [image] = new lib.HeifDecoder().decode(bytes);
  const [width, height] = [image.get_width(), image.get_height()];
  const shown = await new Promise((resolve) => image.display({ data: new Uint8ClampedArray(width * height * 4), width, height }, resolve));
  image.free?.();
  return shown.data;
}

const planes = (file, skip) => execFileSync('ffmpeg', ['-v', 'error', '-skip_loop_filter', skip, '-i', file,
  '-filter_complex', '[0:g:0]format=yuvj420p[o]', '-map', '[o]', '-f', 'rawvideo', '-'], { maxBuffer: 1 << 26 });

function lumaOff(rgba, yuv) {
  let worst = 0;
  for (let i = 0; i < rgba.length; i += 4) {
    const [r, g, b] = [rgba[i], rgba[i + 1], rgba[i + 2]];
    if (Math.min(r, g, b) > 0 && Math.max(r, g, b) < 255) worst = Math.max(worst, Math.abs(0.299 * r + 0.587 * g + 0.114 * b - yuv[i >> 2]));
  }
  return worst;
}

function rgbOff(rgba, yuv, width, height) {
  const size = width * height;
  let worst = 0;
  for (let i = 0; i < size; i++) {
    const at = size + ((i / width) >> 1) * (width >> 1) + ((i % width) >> 1);
    const [y, u, v] = [yuv[i], yuv[at] - 128, yuv[at + (size >> 2)] - 128];
    [y + 1.402 * v, y - 0.344136 * u - 0.714136 * v, y + 1.772 * u].forEach((c, k) => {
      worst = Math.max(worst, Math.abs(Math.round(Math.min(255, Math.max(0, c))) - rgba[4 * i + k]));
    });
  }
  return worst;
}

const work = mkdtempSync(join(tmpdir(), 'ride-'));
const worst = { ours: 0, theirs: 0, psnr: Infinity };
const pictures = splitPack(new Uint8Array(readFileSync(new URL('ride.pack', import.meta.url))));
try {
  for (const bytes of pictures) {
    const file = join(work, 'picture.heic');
    writeFileSync(file, bytes);
    const image = decode(bytes);
    const { width, height } = image;
    const ours = image.intoRgba();
    const theirs = await libheif(bytes);
    worst.ours = Math.max(worst.ours, lumaOff(ours, planes(file, 'none')));
    worst.theirs = Math.max(worst.theirs, rgbOff(theirs, planes(file, 'all'), width, height));
    worst.psnr = Math.min(worst.psnr, psnrRgb(ours, theirs));
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
console.log(`${pictures.length} pictures. heic-rs: luma within ${worst.ours.toFixed(2)} of the filtered decode. `
  + `libheif-js: RGB within ${worst.theirs} of the unfiltered one. Between the two: at least ${worst.psnr.toFixed(1)} dB.`);
if (worst.ours > 0.51 || worst.theirs > 1) process.exit(1);
