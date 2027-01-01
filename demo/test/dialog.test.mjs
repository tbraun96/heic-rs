import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dialogHtml } from '../lib/dialog.mjs';

const competitor = JSON.parse(readFileSync(new URL('../competitor.json', import.meta.url), 'utf8'));
const spec = {
  competitor,
  heicRsVersion: '9.9.9',
  images: [{ url: '/demo/a.heic', label: '2×2, 1 tile' }, { url: '/demo/b.heic', label: '4×4, 4 tiles' }],
  ride: { url: '/demo/ride.pack', licence: '/demo/ride-LICENSE.txt', bytes: 1234, pictures: 90 },
};

test('the dialog is labelled by its own heading and described by the conditions', () => {
  const html = dialogHtml(spec);
  assert.match(html, /<dialog id="speed-demo"[^>]* role="dialog"/);
  assert.match(html, /aria-labelledby="speed-demo-h"/);
  assert.match(html, /<h2 class="h" id="speed-demo-h">Live speed demo<\/h2>/);
  assert.match(html, /aria-describedby="speed-demo-how-ride"/);
  assert.match(html, /id="speed-demo-how-photo">[^<]*measured on your device, one at a time, same file/);
});

test('the competitor is named with its version, on the right, with its licence and source in the footer', () => {
  const html = dialogHtml(spec);
  const order = [...html.matchAll(/data-decoder="([^"]+)"/g)].map((m) => m[1]);
  assert.deepEqual(order, ['heic-rs', competitor.name, 'heic-rs', competitor.name]);
  assert.ok(html.includes(`data-label="${competitor.name} ${competitor.version}"`));
  assert.ok(html.includes('data-label="heic-rs 9.9.9"'));
  assert.ok(html.includes(`under ${competitor.license}`));
  assert.ok(html.includes(`href="/demo/${competitor.licenseServedAs}"`));
  assert.ok(html.includes(`href="${competitor.source}"`));
});

test('each pane shows download + start-up, first decode and the warm median', () => {
  const html = dialogHtml(spec);
  for (const f of ['start', 'first', 'median', 'n']) assert.equal(html.split(`data-f="${f}"`).length - 1, 2, f);
  assert.equal(html.split('download + start-up').length - 1, 2);
});

test('the ride is the first choice and the only one checked; each photo is a choice after it', () => {
  const radios = [...dialogHtml(spec).matchAll(/<input type="radio"[^>]*>/g)].map((m) => m[0]);
  assert.equal(radios.length, 3);
  assert.match(radios[0], /data-kind="ride" value="\/demo\/ride\.pack" checked/);
  assert.match(radios[1], /data-kind="photo" value="\/demo\/a\.heic">/);
  assert.match(radios[2], /data-kind="photo" value="\/demo\/b\.heic">/);
});

test('the clip is credited with its author, source, licence and what was changed', () => {
  const html = dialogHtml(spec);
  for (const part of ['Copyright (C) Neil Birkbeck', 'https://media.xiph.org/video/aomctc/test_set/a2_2k/MountainBike_1920x1080_30fps_8bit.y4m',
    'https://creativecommons.org/licenses/by-sa/4.0/', 'href="/demo/ride-LICENSE.txt"', 'Adapted: the first 90 frames']) assert.ok(html.includes(part), part);
});

test('the dialog says that every frame is a HEIC picture and who made the pictures', () => {
  const html = dialogHtml(spec);
  assert.match(html, /HEIC is a picture format, not a video format: every frame here is a HEIC picture of its own, 90 of them/);
  assert.match(html, /made with Apple's HEIC encoder/);
});
