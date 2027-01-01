// The site's add-on (refresh.toml `addon`): GeoHarness's project generator imports this module and adds the live
// hero and the speed demo it returns (GeoHarness docs/project-sites.md, "Add-ons"). This file does the reading;
// demo/lib/addon.mjs decides. Needs demo/.build/ from demo/prepare.sh.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { IMAGES, builtFiles, demoAddon } from './lib/addon.mjs';
import { splitPack } from './lib/pack.mjs';
import { parseProbe } from './lib/probe.mjs';

export default async function addon({ root, pkg }) {
  const need = (file) => {
    const path = join(root, 'demo/.build', file);
    if (!existsSync(path)) throw new Error(`demo/.build/${file}: missing; run demo/prepare.sh first`);
    return path;
  };
  const built = (file) => readFileSync(need(file), 'utf8');
  const competitor = JSON.parse(readFileSync(join(root, 'demo/competitor.json'), 'utf8'));
  for (const f of builtFiles(competitor)) need(f);
  const { build } = JSON.parse(built('build.json'));
  if (build !== 'simd') throw new Error(`demo/.build holds the ${build} build; the site serves simd (bench/browser/README.md)`);
  const probes = Object.fromEntries(IMAGES.map((i) => [i, parseProbe(built(`${i}.probe.txt`), i)]));
  const pack = new Uint8Array(readFileSync(join(root, 'demo/ride/ride.pack')));
  const ride = { bytes: pack.length, pictures: splitPack(pack).length };
  return demoAddon({ competitor, heicRsVersion: pkg.version, probes, ride });
}
