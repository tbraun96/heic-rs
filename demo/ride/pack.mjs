// Join HEIC files into one pack (the format is in ../lib/pack.mjs).
// Usage: node demo/ride/pack.mjs <out.pack> <a.heic> <b.heic> ...
import { readFileSync, writeFileSync } from 'node:fs';
import { joinPack } from '../lib/pack.mjs';

const [out, ...files] = process.argv.slice(2);
if (!out || files.length === 0) throw new Error('usage: node demo/ride/pack.mjs <out.pack> <a.heic> ...');
const pack = joinPack(files.map((f) => new Uint8Array(readFileSync(f))));
writeFileSync(out, pack);
console.log(`${out}: ${files.length} pictures, ${pack.length} bytes`);
