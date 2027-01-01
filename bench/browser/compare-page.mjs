// Page side of compare.mjs: one worker for each decoder, the same bytes to all in turn.
import { shuffled } from '/side/any/lib/stats.mjs';
import { digest } from '/digest.mjs';

const workerOf = (side) => (side === 'libheif-js' ? 'worker-libheif.mjs' : 'worker-heic-rs.mjs');

const ask = (worker, bytes, wantPixels) => new Promise((resolve, reject) => {
  worker.onmessage = ({ data }) => (data.ok ? resolve(data) : reject(new Error(data.error)));
  worker.onerror = (e) => reject(new Error(e.message || 'the worker failed to start'));
  worker.postMessage({ bytes: bytes.slice(), wantPixels, fresh: false });
});

// Gives the milliseconds of every decode, times[side][picture][round], and for each side the
// pictures whose pixels are not those of `digests`, by their place in the list.
async function compare({ sides, urls, digests, rounds }) {
  const workers = sides.map((s) => new Worker(`/side/${s}/${workerOf(s)}`, { type: 'module' }));
  const pictures = [];
  for (const url of urls) pictures.push(new Uint8Array(await (await fetch(url)).arrayBuffer()));
  const wrong = sides.map(() => new Set());
  const check = async () => {
    for (const [i, bytes] of pictures.entries()) {
      for (const [s, side] of sides.entries()) {
        const { rgba } = await ask(workers[s], bytes, true);
        if (side !== 'libheif-js' && digest(rgba) !== digests[i]) wrong[s].add(i);
      }
    }
  };
  // Once through everything unmeasured, which also compiles the decoders' hot code.
  await check();
  const times = sides.map(() => pictures.map(() => []));
  for (let round = 0; round < rounds; round++) {
    for (const [i, bytes] of pictures.entries()) {
      for (const s of shuffled([...sides.keys()], Math.random)) {
        times[s][i].push((await ask(workers[s], bytes, false)).decodeMs);
      }
    }
  }
  // Again, now that every engine runs its most optimised code.
  await check();
  for (const w of workers) w.terminate();
  return { times, wrong: wrong.map((w) => [...w]) };
}

const answer = await compare(await (await fetch('/job')).json())
  .catch((error) => ({ error: String(error) }));
await fetch('/result', { method: 'POST', body: JSON.stringify(answer) });
