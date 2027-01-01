import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { joinPack, splitPack } from '../lib/pack.mjs';

test('what is joined comes apart again', () => {
  const pictures = [new Uint8Array([1, 2, 3]), new Uint8Array([4]), new Uint8Array([5, 6])];
  assert.deepEqual(splitPack(joinPack(pictures)).map((p) => [...p]), pictures.map((p) => [...p]));
});

test('a download cut short, or with something after it, is refused', () => {
  const pack = joinPack([new Uint8Array([1, 2, 3]), new Uint8Array([4])]);
  for (let cut = 0; cut < pack.length; cut++) assert.throws(() => splitPack(pack.subarray(0, cut)), /did not arrive whole/, `${cut} bytes`);
  assert.throws(() => splitPack(new Uint8Array([...pack, 0])), /did not arrive whole/);
});

test('the committed ride is 90 HEIC files in under 6 MB', () => {
  const pack = new Uint8Array(readFileSync(new URL('../ride/ride.pack', import.meta.url)));
  const pictures = splitPack(pack);
  assert.equal(pictures.length, 90);
  assert.ok(pack.length < 6e6);
  for (const p of pictures) assert.equal(Buffer.from(p.subarray(4, 12)).toString(), 'ftypheic');
});
