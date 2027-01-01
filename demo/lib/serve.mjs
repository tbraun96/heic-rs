// A static server for site-dist that sends the headers site-dist/_headers gives "/*" (the CSP
// above all), so local checks see what Cloudflare serves. One directive is left out, because this
// server speaks plain http and WebKit applies it to 127.0.0.1 too: upgrade-insecure-requests.
// For the e2e check only.
import { createServer } from 'node:http';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';

const TYPES = { '.html': 'text/html; charset=utf-8', '.mjs': 'text/javascript', '.js': 'text/javascript',
  '.wasm': 'application/wasm', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png',
  '.avif': 'image/avif', '.heic': 'image/heic', '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8' };

export function headersForAll(text) {
  const lines = text.split('\n');
  const start = lines.indexOf('/*');
  if (start === -1) throw new Error('_headers: no "/*" rule');
  const out = {};
  for (const line of lines.slice(start + 1)) {
    if (!/^\s+\S/.test(line)) break;
    if (line.trim().startsWith('#')) continue;
    const at = line.indexOf(':');
    out[line.slice(0, at).trim()] = line.slice(at + 1).trim().replace(/;?\s*upgrade-insecure-requests/, '');
  }
  return out;
}

export function serve(dist) {
  const headers = headersForAll(readFileSync(join(dist, '_headers'), 'utf8'));
  const server = createServer((req, res) => {
    let path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname));
    if (path.includes('..')) { res.writeHead(400).end(); return; }
    if (path.endsWith('/')) path += 'index.html';
    let file = join(dist, path);
    let status = 200;
    if (!existsSync(file) || !statSync(file).isFile()) { file = join(dist, '404.html'); status = 404; }
    res.writeHead(status, { ...headers, 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' });
    res.end(readFileSync(file));
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () =>
    resolve({ origin: `http://127.0.0.1:${server.address().port}`, close: () => server.close() })));
}
