// Decoders side by side on many pictures, in Chromium, WebKit and Firefox.
// Usage: node bench/browser/compare.mjs <rounds> <browser,browser> <side=dir>... -- <set=dir>...
//   A side is a wasm package built by wasm/build.sh, or the directory with libheif-bundle.mjs
//   from demo/fetch-competitor.mjs when its name is `libheif-js`. A set is a directory of .heic
//   files. Playwright comes from demo/ (`npm ci --prefix demo`).
// Every decoder keeps one worker, all see the same bytes, and they take turns on each picture in
// a random order. The heic-rs sides must give the same pixels, or the run fails.
// Firefox has to be a release of Mozilla's, named by the variable FIREFOX: Playwright's own build
// ran WebAssembly ten times slower on macOS, for every decoder. The page reports over HTTP.
// Prints a table and one JSON line per browser and set.
import { createServer } from 'node:http';
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join, dirname, extname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import os from 'node:os';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const [roundsArg, browsersArg, ...rest] = process.argv.slice(2);
const split = rest.indexOf('--');
const rounds = Number(roundsArg);
if (!(rounds >= 3) || split < 1) throw new Error('see the usage at the top of this file');
const pairs = (list) => list.map((s) => [s.slice(0, s.indexOf('=')), resolve(s.slice(s.indexOf('=') + 1))]);
const sides = new Map(pairs(rest.slice(0, split)));
const sets = pairs(rest.slice(split + 1)).map(([name, dir]) => ({
  name, dir, files: readdirSync(dir).filter((f) => f.endsWith('.heic')).sort(),
}));

const types = { '.html': 'text/html', '.mjs': 'text/javascript', '.js': 'text/javascript',
  '.wasm': 'application/wasm', '.heic': 'image/heic' };
const fileFor = (path) => {
  const [, area, name, ...tail] = decodeURIComponent(path).split('/');
  const file = tail.join('/');
  if (area === 'set') return join(sets.find((s) => s.name === name).dir, file);
  if (area !== 'side') return join(root, 'bench/browser', area === 'compare-page.mjs' ? area : 'compare.html');
  return /^(heic_rs_wasm|libheif-bundle)/.test(file) ? join(sides.get(name), file) : join(root, 'demo', file);
};
let job = null; // what the open page is asked to do, and who waits for its answer
const server = createServer(async (req, res) => {
  if (req.url === '/job') { res.end(JSON.stringify(job.ask)); return; }
  if (req.url === '/result') {
    let body = '';
    for await (const chunk of req) body += chunk;
    res.end();
    const { error, times } = JSON.parse(body);
    if (error) job.reject(new Error(error)); else job.resolve(times);
    return;
  }
  try {
    const file = fileFor(new URL(req.url, 'http://x').pathname);
    const body = readFileSync(file);
    // Isolated from other origins, a page gets a clock finer than a millisecond.
    res.writeHead(200, { 'content-type': types[extname(file)], 'cross-origin-opener-policy': 'same-origin',
      'cross-origin-embedder-policy': 'require-corp', 'cross-origin-resource-policy': 'same-origin' });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const origin = `http://127.0.0.1:${server.address().port}`;

// Opens `url` in an engine; gives the engine's name and version, and how to close it.
const playwright = createRequire(join(root, 'demo/package.json'))('playwright');
async function open(engine, url) {
  if (engine !== 'firefox') {
    const browser = await playwright[engine].launch();
    await (await browser.newPage()).goto(url);
    return { title: `${engine} ${browser.version()}`, close: () => browser.close() };
  }
  const firefox = process.env.FIREFOX;
  if (!firefox) throw new Error('FIREFOX must name a Firefox executable');
  const version = execFileSync(firefox, ['--version'], { encoding: 'utf8' }).trim().split(' ').at(-1);
  const profile = mkdtempSync(join(os.tmpdir(), 'heic-rs-firefox-'));
  const child = spawn(firefox, ['--headless', '--no-remote', '--profile', profile, url],
    { stdio: 'ignore' });
  child.on('error', (e) => job.reject(e));
  return { title: `firefox ${version}`, close: async () => {
    child.kill();
    await new Promise((r) => (child.exitCode ?? child.signalCode) === null ? child.once('exit', r) : r());
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
  } };
}

// One set in one engine: times[side][picture] is that picture's decode times.
async function measure(engine, ask) {
  const answer = new Promise((resolve, reject) => { job = { ask, resolve, reject }; });
  const late = setTimeout(() => job.reject(new Error(`${engine} gave no answer`)), 30 * 60_000);
  const { title, close } = await open(engine, `${origin}/`);
  try {
    return { title, times: await answer };
  } finally {
    clearTimeout(late);
    await close();
  }
}

const median = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)];
const mean = (v) => v.reduce((a, b) => a + b, 0) / v.length;
const names = [...sides.keys()];
const last = names.at(-1);
console.log(`${os.cpus()[0].model}, ${os.platform()} ${os.release()}; mean over the pictures of each one's median of ${rounds}`);
console.log(`\n| Browser | Pictures | ${names.map((n) => `${n} (ms)`).join(' | ')} | ${names.slice(0, -1).map((n) => `${n} / ${last}, least to most`).join(' | ')} |`);
console.log(`|---|---|${names.map(() => '--:|').join('')}${names.slice(1).map(() => '--:|').join('')}`);
const records = [];
for (const engine of browsersArg.split(',')) {
  for (const set of sets) {
    const urls = set.files.map((f) => `/set/${set.name}/${encodeURIComponent(f)}`);
    const { title, times } = await measure(engine, { sides: names, urls, rounds });
    const medians = names.map((_, s) => times[s].map(median));
    const ratios = names.slice(0, -1).map((_, s) => medians[s].map((v, i) => v / medians.at(-1)[i]));
    const means = medians.map(mean);
    const against = ratios.map((r, s) =>
      `${(means[s] / means.at(-1)).toFixed(2)} (${Math.min(...r).toFixed(2)} to ${Math.max(...r).toFixed(2)})`);
    console.log(`| ${title} | ${set.name} (${urls.length}) | ${means.map((v) => v.toFixed(2)).join(' | ')} | ${against.join(' | ')} |`);
    records.push({ browser: title, set: set.name, files: set.files,
      medians: Object.fromEntries(names.map((n, s) => [n, medians[s].map((v) => Number(v.toFixed(3)))])) });
  }
}
console.log();
for (const r of records) console.log(JSON.stringify(r));
server.close();
