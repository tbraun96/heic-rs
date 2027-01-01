// The decoders are functions that take a set time on a clock of this test's own, so that what runs
// together and what runs alone can be read from the log. RideRun, Transport and Meter are real.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { RideRun } from '../lib/ride-run.mjs';
import { Transport } from '../lib/transport.mjs';

const SPEED = { fast: 20, slow: 50 };

// A clock that jumps to the next decode to finish once every caller is waiting.
function world({ broken = null, stopAfter = Infinity } = {}) {
  let t = 0;
  const due = [];
  const log = [];
  const transport = new Transport(() => t);
  const tick = () => setImmediate(() => {
    if (due.length === 0) return;
    due.sort((a, b) => a.at - b.at);
    const next = due.shift();
    t = next.at;
    next.finish();
    tick();
  });
  const ask = (decoder, picture) => new Promise((resolve, reject) => {
    const start = t;
    if (due.length === 0) tick();
    due.push({ at: t + SPEED[decoder], finish: () => {
      if (decoder === broken) return reject(new Error('no wasm'));
      log.push({ decoder, picture, start, end: t });
      if (log.length === stopAfter) transport.stop();
      resolve({ decodeMs: SPEED[decoder] });
    } });
  });
  const failed = [];
  const turns = [];
  const ride = new RideRun({ decoders: ['fast', 'slow'], pictures: 10, ask, transport, random: () => 0,
    onFrame: () => {}, onTurn: (d) => turns.push(d), onFail: (d) => failed.push(d) });
  return { ride, log, turns, failed };
}
const overlaps = (log) => log.some((a) => log.some((b) => a.decoder !== b.decoder && a.start < b.end && b.start < a.end));

test('side by side, both run at once, each at its own pace, round the clip in order', async () => {
  const { ride, log } = world();
  await ride.race(1000);
  const pictures = (d) => log.filter((e) => e.decoder === d).map((e) => e.picture);
  assert.ok(overlaps(log));
  assert.equal(pictures('fast').length, 50);
  assert.equal(pictures('slow').length, 20);
  assert.deepEqual(pictures('fast').slice(0, 12), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1]);
});

test('measured alone, never two at once, both on the same pictures, and the figure is the decoder\'s own', async () => {
  const { ride, log, turns } = world();
  await ride.race(1000);
  const before = log.length;
  const result = await ride.alone();
  const alone = log.slice(before);
  const pictures = (d) => alone.filter((e) => e.decoder === d).map((e) => e.picture);
  assert.ok(!overlaps(alone));
  assert.deepEqual(pictures('fast'), pictures('slow'));
  assert.ok(pictures('fast').length > 0);
  assert.deepEqual([...result], [['fast', 50], ['slow', 20]]);
  assert.equal(turns.length, 8);
});

test('a decoder that fails is left out and the other goes on', async () => {
  const { ride, log, failed } = world({ broken: 'slow' });
  await ride.race(200);
  assert.deepEqual(failed, ['slow']);
  assert.equal(log.length, 10);
  assert.deepEqual([...(await ride.alone()).keys()], ['fast']);
});

test('stopping ends the race and gives no figure', async () => {
  const { ride, log } = world({ stopAfter: 5 });
  await ride.race(1000);
  assert.ok(log.length <= 6);
  assert.equal(await ride.alone(), null);
});
