import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Transport } from '../lib/transport.mjs';

test('the clock stands still while anything holds it', () => {
  let t = 1000;
  const transport = new Transport(() => t);
  t += 300;
  assert.equal(transport.elapsed(), 300);
  transport.hold('visitor');
  t += 5000;
  transport.hold('hidden');
  transport.release('visitor');
  t += 5000;
  assert.equal(transport.elapsed(), 300);
  assert.ok(transport.held);
  transport.release('hidden');
  t += 50;
  assert.equal(transport.elapsed(), 350);
});

test('a waiting decoder goes on when released and ends when stopped', async () => {
  const transport = new Transport(() => 0);
  assert.equal(await transport.ready(), true);
  transport.hold('visitor');
  let answer = 'waiting';
  const waiting = transport.ready().then((go) => { answer = go; });
  await new Promise(setImmediate);
  assert.equal(answer, 'waiting');
  transport.release('visitor');
  await waiting;
  assert.equal(answer, true);
  transport.hold('visitor');
  const ending = transport.ready();
  transport.stop();
  assert.equal(await ending, false);
  assert.equal(await transport.ready(), false);
});
