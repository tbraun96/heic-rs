// Does a wasm build give the pixels of the native decoder in every browser?
// Usage: cargo run --release --example digest -- <file.heic>... > expected.txt
//        node bench/browser/pixels.mjs <wasm package> <rounds> <browser,browser> < expected.txt
// Decodes every file once, then <rounds> times over, and then once more: an engine compiles the
// decoder anew while it runs, and a fault can come with its most optimised code only. Fails when
// any picture has other pixels in any browser. browsers.mjs says where the browsers come from.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { serveDecoders } from './browsers.mjs';

const [pkg, roundsArg, browsersArg] = process.argv.slice(2);
const rounds = Number(roundsArg);
if (!browsersArg || !(rounds >= 1)) throw new Error('see the usage at the top of this file');
const expected = readFileSync(0, 'utf8').trim().split('\n').map((line) => {
  const [, sum, file] = /^(\d+) (.+\.heic)$/.exec(line);
  return { file, digest: Number(sum) };
});

const { measure, close } = await serveDecoders(new Map([['head', resolve(pkg)]]), new Map([['files', resolve('.')]]));
let failed = false;
for (const engine of browsersArg.split(',')) {
  const { title, wrong: [wrong] } = await measure(engine, {
    sides: ['head'],
    urls: expected.map((e) => `/set/files/${e.file.split('/').map(encodeURIComponent).join('/')}`),
    digests: expected.map((e) => e.digest),
    rounds,
  });
  console.log(`${title}: ${expected.length - wrong.length} of ${expected.length} pictures have the native decoder's pixels`);
  for (const i of wrong) console.log(`  other pixels: ${expected[i].file}`);
  failed ||= wrong.length > 0;
}
close();
if (failed) process.exitCode = 1;
