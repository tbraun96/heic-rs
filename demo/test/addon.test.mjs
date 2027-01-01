import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { demoAddon, demoFiles } from '../lib/addon.mjs';

const competitor = JSON.parse(readFileSync(new URL('../competitor.json', import.meta.url), 'utf8'));
const probes = { 'photo-2048': { width: 2048, height: 1536, tiles: 12 }, 'checker-1024': { width: 1024, height: 1024, tiles: 4 } };
const result = demoAddon({ competitor, heicRsVersion: '9.9.9', probes, ride: { bytes: 1234, pictures: 90 } });

// The add-on contract is checked by GeoHarness's generator, which validates this module's result on every build
// (dry run and deploy), and the CSP it widens to by demo/e2e.mjs, which runs the demo under the built site's headers.
test('the CSP widens by self scripts, wasm and workers, and by nothing else', () => {
  assert.deepEqual(result.csp, { selfScripts: true, wasm: true, workers: true });
});

test('everything is served under /demo/: committed modules and images, and the built files', () => {
  const files = demoFiles(competitor);
  assert.ok(Object.keys(files).every((to) => to.startsWith('demo/')));
  assert.equal(files['demo/modal.mjs'], 'demo/modal.mjs');
  assert.equal(files['demo/photo-2048.heic'], 'tests/fixtures/photo-2048.heic');
  assert.equal(files[`demo/${competitor.servedAs}`], `demo/.build/${competitor.servedAs}`);
  assert.equal(files['demo/ride.pack'], 'demo/ride/ride.pack');
  assert.equal(files['demo/ride-LICENSE.txt'], 'demo/ride/LICENSE.txt');
  assert.equal(files['demo/heic_rs_wasm_bg.wasm'], 'demo/.build/heic_rs_wasm_bg.wasm');
});

test('every module the demo imports is served', () => {
  const files = demoFiles(competitor);
  const own = Object.entries(files).filter(([to]) => to.endsWith('.mjs') && !to.includes(competitor.servedAs));
  for (const [to, from] of own) {
    const source = readFileSync(new URL(`../../${from}`, import.meta.url), 'utf8');
    for (const [, path] of source.matchAll(/^import .* from '(\.[^']+)'/gm)) {
      const target = new URL(path, `http://x/${to}`).pathname.slice(1);
      assert.ok(files[target], `${to} imports ${target}, which is not served`);
    }
  }
});

test('the boot script loads the dialog\'s code only on the click', () => {
  assert.match(result.script, /addEventListener\('click',\(\)=>import\('\/demo\/modal\.mjs'\)/);
  assert.doesNotMatch(result.home.afterStats + result.home.endOfMain, /<script|src="\/demo\/[^"]+\.(mjs|wasm)"/);
});
