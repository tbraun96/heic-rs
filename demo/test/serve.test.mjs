import { test } from 'node:test';
import assert from 'node:assert/strict';
import { headersForAll } from '../lib/serve.mjs';

test('the "/*" rule\'s headers are read, and comment lines in it are skipped as Cloudflare skips them', () => {
  const text = '/*\n  # BEGIN GeoHarness\n  Content-Security-Policy: default-src \'self\'\n  X-Content-Type-Options: nosniff\n  # END GeoHarness\n/demo/*\n  Cache-Control: no-store\n';
  assert.deepEqual(headersForAll(text), { 'Content-Security-Policy': "default-src 'self'", 'X-Content-Type-Options': 'nosniff' });
});

test('upgrade-insecure-requests is left out, and only that', () => {
  const csp = (v) => headersForAll(`/*\n  Content-Security-Policy: ${v}\n`)['Content-Security-Policy'];
  assert.equal(csp("script-src 'self'; upgrade-insecure-requests"), "script-src 'self'");
});

test('a _headers file with no "/*" rule is an error', () => {
  assert.throws(() => headersForAll('/demo/*\n  Cache-Control: no-store\n'), /no "\/\*" rule/);
});
