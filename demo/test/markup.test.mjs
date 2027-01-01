import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { bootScript, liveSectionHtml } from '../lib/markup.mjs';

const competitor = JSON.parse(readFileSync(new URL('../competitor.json', import.meta.url), 'utf8'));
const spec = {
  competitor,
  heicRsVersion: '9.9.9',
  images: [{ url: '/demo/a.heic', label: '2×2, 1 tile' }, { url: '/demo/b.heic', label: '4×4, 4 tiles' }],
  hero: { url: '/demo/a.heic', poster: '/demo/a.avif', width: 4, height: 3, alt: 'alt <text>',
    posterCaption: 'poster', description: 'desc', demoNote: 'note' },
};

test('the live section escapes text and sizes the poster to the image', () => {
  const html = liveSectionHtml(spec);
  assert.ok(html.includes('alt="alt &lt;text&gt;"'));
  assert.ok(html.includes('width="4" height="3"'));
  assert.ok(html.includes('data-heic="/demo/a.heic"'));
});

test('the boot script imports the dialog only inside the click handler, the hero only after load', () => {
  const boot = bootScript();
  const click = boot.indexOf("addEventListener('click',");
  assert.ok(click !== -1 && boot.indexOf("import('/demo/modal.mjs')") > click);
  assert.equal(boot.split('import(').length - 1, 2);
  assert.match(boot, /addEventListener\('load',go/);
  assert.ok(!/fetch|Worker|wasm/.test(boot), 'nothing is fetched from the boot script itself');
});
