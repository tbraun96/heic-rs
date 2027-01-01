// The speed-demo dialog as HTML: the mountain bike ride first, the photo comparison second. What
// carries data-for belongs to one of the two and is hidden with the other (modal.mjs). Pure.
// `spec` comes from demo/lib/addon.mjs: { competitor (competitor.json), heicRsVersion, ride, images }.
import { esc } from './markup.mjs';

const CLIP = 'https://media.xiph.org/video/aomctc/test_set/a2_2k/MountainBike_1920x1080_30fps_8bit.y4m';
const CC = 'https://creativecommons.org/licenses/by-sa/4.0/';

const X_ICON = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" '
  + 'stroke-linecap="round" aria-hidden="true" focusable="false"><path d="M6 6l12 12M18 6L6 18"/></svg>';

const RIDE_STATS = `<dl class="ride-stats">
<div><dt>fps now</dt><dd data-f="now">–</dd></div>
<div><dt>frames done</dt><dd data-f="done">–</dd></div>
<div><dt>fps alone</dt><dd data-f="alone">–</dd></div>
</dl>`;

const PHOTO_STATS = `<dl>
<div><dt>download + start-up</dt><dd data-f="start">–</dd></div>
<div><dt>first decode</dt><dd data-f="first">–</dd></div>
<div><dt>decode, median of <span data-f="n">0</span> warm runs</dt><dd data-f="median">–</dd></div>
</dl>`;

function pane(kind, { name, sub, version }, size, stats) {
  const id = `pane-${kind}-${name}`;
  return `<section class="demo-pane" data-decoder="${esc(name)}" data-label="${esc(`${name} ${version}`)}" aria-labelledby="${esc(id)}">
<h3 class="h" id="${esc(id)}">${esc(name)} <span class="chip ver">${esc(version)}</span></h3>
<p class="demo-sub">${esc(sub)}</p>
<div class="demo-img"><canvas ${size} role="img" aria-label="${esc(`${kind === 'ride' ? 'The ride' : 'The image'} as ${name} decoded it`)}"></canvas></div>
${stats}
</section>`;
}

function rideNotes({ competitor: c, ride }) {
  return `<div data-for="ride">
<p id="speed-demo-how-ride">HEIC is a picture format, not a video format: every frame here is a HEIC picture of its own, ${ride.pictures} of them at 1280×720. `
  + 'Both decoders start together, each on one thread in its own Web Worker, and show each picture as soon as it is decoded, so the clip plays as fast as each can go, not at its real speed. '
  + 'Running together they share your device, so afterwards each is measured alone on the same pictures, in random order: HEIC bytes to RGBA pixels. That is the figure in the result.</p>'
  + `<p>The pictures were made with Apple's HEIC encoder (sips, macOS 27.4); pictures from another encoder can change the result. The two outputs differ slightly: `
  + `${esc(c.name)} as published leaves out HEVC's deblocking and SAO filters, and heic-rs applies them.</p>
<p class="demo-foot">Clip: <a href="${CLIP}">Digital Video Sequence "Mountain Bike"</a>, Copyright (C) Neil Birkbeck, <a href="${CC}">CC BY-SA 4.0</a>. `
  + `Adapted: the first ${ride.pictures} frames, scaled to 1280×720 and saved as HEIC pictures, under <a href="${esc(ride.licence)}">the same licence</a>.</p>
</div>`;
}

export function dialogHtml(spec) {
  const { competitor: c, heicRsVersion, images, ride } = spec;
  const decoders = [
    { name: 'heic-rs', sub: 'pure Rust compiled to WebAssembly', version: heicRsVersion },
    { name: c.name, sub: 'libheif compiled to WebAssembly', version: c.version },
  ];
  const panes = (kind, size, stats) => `<div class="demo-panes">\n${decoders.map((d) => pane(kind, d, size, stats)).join('\n')}\n</div>`;
  const radio = (kind, value, label, checked) => `<label><input type="radio" name="demo-image" data-kind="${kind}" value="${esc(value)}"${checked ? ' checked' : ''}> <span>${label}</span></label>`;
  return `<dialog id="speed-demo" class="glass demo" role="dialog" aria-modal="true" aria-labelledby="speed-demo-h" aria-describedby="speed-demo-how-ride">
<div class="demo-head"><h2 class="h" id="speed-demo-h">Live speed demo</h2>`
  + `<button class="segbtn" type="button" data-demo-close aria-label="Close the speed demo">${X_ICON}</button></div>
<fieldset class="demo-pick"><legend>Pictures</legend>${radio('ride', ride.url, 'Mountain bike ride', true)}`
  + `${images.map((im) => radio('photo', im.url, `<span class="wide">One picture, </span>${esc(im.label)}`, false)).join('')}</fieldset>
<div class="ride" data-for="ride" data-pack="${esc(ride.url)}" data-bytes="${ride.bytes}">
<p class="ride-headline" role="status" data-demo-headline></p>
${panes('ride', 'width="1280" height="720"', RIDE_STATS)}
<progress class="demo-progress" aria-label="Loading the pictures and the decoders" hidden></progress>
</div>
<div class="photo" data-for="photo" hidden>
<p id="speed-demo-how-photo">Two decoders turn the same HEIC file into pixels: measured on your device, one at a time, same file, in a random order each round, each in its own Web Worker. Download + start-up is fetching, compiling and starting the decoder; decode is HEIC bytes to RGBA pixels.</p>
${panes('photo', 'width="4" height="3"', PHOTO_STATS)}
</div>
<p class="demo-status" role="status" data-demo-status></p>
<p class="demo-actions"><button class="btn primary" type="button" data-demo-toggle data-for="ride">Pause</button>`
  + `<button class="btn ghost glass" type="button" data-demo-again disabled>Run again</button>`
  + `<button class="btn ghost glass" type="button" data-demo-close>Close</button></p>
${rideNotes(spec)}
<p class="demo-foot">${esc(c.name)} ${esc(c.version)} is published by its authors under ${esc(c.license)} and is served here unmodified, as a separate file, from its npm package: `
  + `<a href="/demo/${esc(c.licenseServedAs)}">its licence</a> · <a href="${esc(c.source)}">its source</a> · <a href="${esc(c.upstream)}">libheif's source</a>.</p>
</dialog>`;
}
