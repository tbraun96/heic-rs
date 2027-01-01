// The site add-on's result (the contract of GeoHarness's generator/lib/addon.mjs): the live hero and the speed demo's
// markup, CSS, boot script, the files they serve under /demo/, and the CSP they need. Pure:
// demo/addon.mjs reads demo/.build/, competitor.json and the probes, then calls demoAddon.
import { imageLabel } from './probe.mjs';
import { DEMO_CSS } from './css.mjs';
import { dialogHtml } from './dialog.mjs';
import { bootScript, liveSectionHtml } from './markup.mjs';

export const HERO = 'photo-2048';
export const IMAGES = ['photo-2048', 'checker-1024'];

// Served from the repository as committed: the demo's own modules and the test images.
const COMMITTED = {
  'hero.mjs': 'demo/hero.mjs', 'modal.mjs': 'demo/modal.mjs',
  'ride-session.mjs': 'demo/ride-session.mjs', 'photo-session.mjs': 'demo/photo-session.mjs',
  'lib/pack.mjs': 'demo/lib/pack.mjs', 'lib/ride.mjs': 'demo/lib/ride.mjs',
  'lib/ride-run.mjs': 'demo/lib/ride-run.mjs', 'lib/transport.mjs': 'demo/lib/transport.mjs',
  'ride.pack': 'demo/ride/ride.pack', 'ride-LICENSE.txt': 'demo/ride/LICENSE.txt',
  'worker-heic-rs.mjs': 'demo/worker-heic-rs.mjs', 'worker-libheif.mjs': 'demo/worker-libheif.mjs',
  'lib/protocol.mjs': 'demo/lib/protocol.mjs', 'lib/runner.mjs': 'demo/lib/runner.mjs',
  'lib/stats.mjs': 'demo/lib/stats.mjs', 'lib/spawn.mjs': 'demo/lib/spawn.mjs',
  ...Object.fromEntries(IMAGES.map((i) => [`${i}.heic`, `tests/fixtures/${i}.heic`])),
};

/** The files demo/prepare.sh builds into demo/.build/ that the site serves. */
export const builtFiles = (competitor) => ['heic_rs_wasm.js', 'heic_rs_wasm_bg.wasm', `${HERO}.avif`, competitor.servedAs, competitor.licenseServedAs];

/** Served path → repository path for everything under /demo/. */
export function demoFiles(competitor) {
  const built = Object.fromEntries(builtFiles(competitor).map((f) => [f, `demo/.build/${f}`]));
  return Object.fromEntries(Object.entries({ ...COMMITTED, ...built }).map(([to, from]) => [`demo/${to}`, from]));
}

/** What the dialog and the hero say, from the probes ({ [image]: { width, height, tiles } }). */
export function demoSpec({ competitor, heicRsVersion, probes, ride }) {
  const hero = probes[HERO];
  return {
    competitor,
    heicRsVersion,
    ride: { url: '/demo/ride.pack', licence: '/demo/ride-LICENSE.txt', ...ride },
    images: IMAGES.map((i) => ({ url: `/demo/${i}.heic`, label: imageLabel(probes[i]) })),
    hero: {
      url: `/demo/${HERO}.heic`, poster: `/demo/${HERO}.avif`, width: hero.width, height: hero.height,
      alt: `A smooth synthetic field of colour, ${hero.width}×${hero.height}: ${HERO}.heic from the heic-rs test fixtures.`,
      posterCaption: 'heic-rs\'s own decode of this file, saved as AVIF when the site was built. The live decode starts once the page has loaded.',
      description: `${HERO}.heic is a ${hero.width}×${hero.height} test image from the repository, stored as ${hero.tiles} tiles. `
        + 'It is synthetic, generated pixel by pixel, not a photograph. Once this page has loaded, heic-rs, compiled to '
        + 'WebAssembly, decodes it in a Web Worker on your device and paints it here.',
      demoNote: `The demo plays a mountain bike ride, one HEIC per frame, through heic-rs and ${competitor.name} ${competitor.version} side by side on your device. Nothing of it downloads until you press the button.`,
    },
  };
}

/**
 * The add-on result. The CSP widens by exactly what the demo uses: its module files ('self'),
 * WebAssembly compilation ('wasm-unsafe-eval') and its decoders' Web Workers (worker-src 'self').
 */
export function demoAddon(input) {
  const spec = demoSpec(input);
  return {
    css: DEMO_CSS,
    home: { afterStats: liveSectionHtml(spec), endOfMain: dialogHtml(spec) },
    script: bootScript(),
    files: demoFiles(input.competitor),
    csp: { selfScripts: true, wasm: true, workers: true },
  };
}
