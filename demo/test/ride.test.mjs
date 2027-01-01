import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Meter, aloneCount, aloneRounds, formatFps, loadingText, rate, verdict } from '../lib/ride.mjs';

test('fps is over the last second only, and unknown before two frames', () => {
  const meter = new Meter();
  assert.equal(meter.fps(), null);
  meter.add(0);
  assert.equal(meter.fps(), null);
  for (let t = 100; t <= 1000; t += 100) meter.add(t); // 10 a second
  assert.equal(meter.fps(), 10);
  for (let t = 1020; t <= 3000; t += 20) meter.add(t); // then 50 a second
  assert.equal(meter.fps(), 50);
  assert.equal(meter.done, 111);
});

test('a decoder slower than one frame a second still has a speed', () => {
  const meter = new Meter();
  for (const t of [0, 4000, 8000]) meter.add(t);
  assert.equal(meter.fps(), 0.25);
});

test('a slow device is measured on fewer pictures, a fast one on all, never on none', () => {
  assert.equal(aloneCount(0, 90), 4);
  assert.equal(aloneCount(8, 90), 20);
  assert.equal(aloneCount(500, 90), 90);
  assert.equal(aloneCount(500, 3), 3);
});

test('the measured pictures span the clip and each is measured equally often', () => {
  const rounds = aloneRounds(20, 90);
  const seen = rounds.flat();
  assert.equal(rounds.length, 4);
  assert.equal(new Set(seen).size, 20);
  assert.equal(seen.length, 40);
  assert.ok(Math.max(...seen) >= 85 && Math.min(...seen) === 0 && Math.max(...seen) < 90);
});

test('the measured rate is the median picture\'s: one stall does not move it', () => {
  assert.equal(rate([20, 20, 20]), 50);
  assert.equal(rate([20, 20, 20, 20, 900]), 50);
});

const say = (ours, theirs) => verdict({ name: 'heic-rs', fps: ours }, { name: 'libheif-js', fps: theirs });

test('faster, slower and equal are each said as they are', () => {
  assert.equal(say(50, 40), 'On this device heic-rs is 1.25 times as fast as libheif-js: 50.0 against 40.0 pictures per second.');
  assert.equal(say(40, 50), 'On this device heic-rs is slower; libheif-js is 1.25 times as fast: 40.0 against 50.0 pictures per second (heic-rs first).');
  for (const [a, b] of [[41, 40], [40, 41], [40, 40]]) assert.match(say(a, b), /about equally fast/);
  assert.match(say(120, 40), /3\.0 times as fast as libheif-js: 120 against 40\.0/);
});

test('numbers as shown', () => {
  assert.equal(formatFps(null), '–');
  assert.equal(formatFps(4.25), '4.3');
  assert.equal(loadingText(2_149_000, 4_814_484), 'Loading the pictures: 2.1 of 4.8 MB.');
});
