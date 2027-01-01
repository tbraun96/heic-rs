// Opens compare-page.mjs in Chromium, WebKit or Firefox and brings back what it reports: the part
// that compare.mjs and pixels.mjs share. Chromium and WebKit are Playwright's, from demo/
// (`npm ci --prefix demo`). Firefox has to be a release of Mozilla's, named by the variable
// FIREFOX: Playwright's own build ran WebAssembly ten times slower on macOS, for every decoder.
// The page reports over HTTP.
import { createServer } from 'node:http';
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { join, dirname, extname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import os from 'node:os';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const types = { '.html': 'text/html', '.mjs': 'text/javascript', '.js': 'text/javascript',
  '.wasm': 'application/wasm', '.heic': 'image/heic' };

// Serves the decoders (`sides`, name to directory) and the pictures (`sets`, name to directory).
// Gives measure(engine, ask), which opens the page in that engine and resolves to its answer and
// the engine's name and version, and close().
export async function serveDecoders(sides, sets) {
  const fileFor = (path) => {
    const [, area, name, ...tail] = decodeURIComponent(path).split('/');
    const file = tail.join('/');
    if (area === 'set') return join(sets.get(name), file);
    if (area !== 'side') return join(root, 'bench/browser', /^(compare-page|digest)\.mjs$/.test(area) ? area : 'compare.html');
    return /^(heic_rs_wasm|libheif-bundle)/.test(file) ? join(sides.get(name), file) : join(root, 'demo', file);
  };
  let job = null; // what the open page is asked to do, and who waits for its answer
  const server = createServer(async (req, res) => {
    if (req.url === '/job') { res.end(JSON.stringify(job.ask)); return; }
    if (req.url === '/result') {
      let body = '';
      for await (const chunk of req) body += chunk;
      res.end();
      const { error, ...answer } = JSON.parse(body);
      if (error) job.reject(new Error(error)); else job.resolve(answer);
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

  return {
    async measure(engine, ask) {
      const answer = new Promise((resolve, reject) => { job = { ask, resolve, reject }; });
      const late = setTimeout(() => job.reject(new Error(`${engine} gave no answer`)), 30 * 60_000);
      const { title, close } = await open(engine, `${origin}/`, (e) => job.reject(e));
      try {
        return { title, ...(await answer) };
      } finally {
        clearTimeout(late);
        await close();
      }
    },
    close: () => server.close(),
  };
}

// Opens `url` in an engine; gives the engine's name and version, and how to close it.
async function open(engine, url, failed) {
  if (engine !== 'firefox') {
    const playwright = createRequire(join(root, 'demo/package.json'))('playwright');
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
  child.on('error', failed);
  return { title: `firefox ${version}`, close: async () => {
    child.kill();
    await new Promise((r) => (child.exitCode ?? child.signalCode) === null ? child.once('exit', r) : r());
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
  } };
}
