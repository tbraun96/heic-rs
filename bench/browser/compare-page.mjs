// Page side of compare.mjs: one worker for each decoder, the same bytes to all in turn.
import { shuffled } from '/side/any/lib/stats.mjs';

const workerOf = (side) => (side === 'libheif-js' ? 'worker-libheif.mjs' : 'worker-heic-rs.mjs');

const ask = (worker, bytes, wantPixels) => new Promise((resolve, reject) => {
  worker.onmessage = ({ data }) => (data.ok ? resolve(data) : reject(new Error(data.error)));
  worker.onerror = (e) => reject(new Error(e.message || 'the worker failed to start'));
  worker.postMessage({ bytes: bytes.slice(), wantPixels, fresh: false });
});

const samePixels = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]);

// Milliseconds of every decode: [side][picture][round].
async function compare({ sides, urls, rounds }) {
  const workers = sides.map((s) => new Worker(`/side/${s}/${workerOf(s)}`, { type: 'module' }));
  const pictures = [];
  for (const url of urls) pictures.push(new Uint8Array(await (await fetch(url)).arrayBuffer()));
  // Once through everything unmeasured: it compiles the decoders' hot code, and gives the pixels.
  for (const [i, bytes] of pictures.entries()) {
    let first = null;
    for (const [s, side] of sides.entries()) {
      const { rgba } = await ask(workers[s], bytes, true);
      if (side === 'libheif-js') continue;
      if (first && !samePixels(first, rgba)) throw new Error(`${side}: other pixels for ${urls[i]}`);
      first ??= rgba;
    }
  }
  const times = sides.map(() => pictures.map(() => []));
  for (let round = 0; round < rounds; round++) {
    for (const [i, bytes] of pictures.entries()) {
      for (const s of shuffled([...sides.keys()], Math.random)) {
        times[s][i].push((await ask(workers[s], bytes, false)).decodeMs);
      }
    }
  }
  for (const w of workers) w.terminate();
  return times;
}

const answer = await compare(await (await fetch('/job')).json())
  .then((times) => ({ times }), (error) => ({ error: String(error) }));
await fetch('/result', { method: 'POST', body: JSON.stringify(answer) });
