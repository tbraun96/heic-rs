// The live hero and the speed-demo dialog as HTML and CSS, and the inline boot script. Pure.
// `spec` comes from demo/lib/addon.mjs: { competitor (competitor.json), heicRsVersion, hero, images }.
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const X_ICON = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" '
  + 'stroke-linecap="round" aria-hidden="true" focusable="false"><path d="M6 6l12 12M18 6L6 18"/></svg>';

export function liveSectionHtml({ hero }) {
  return `<section class="glass panel live" aria-labelledby="live-h">
<figure id="live-hero" class="live-fig" data-heic="${esc(hero.url)}">
<div class="live-box"><img src="${esc(hero.poster)}" width="${hero.width}" height="${hero.height}" alt="${esc(hero.alt)}" fetchpriority="low" decoding="async">` +
`<canvas width="${hero.width}" height="${hero.height}" aria-hidden="true"></canvas></div>
<figcaption data-hero-caption>${esc(hero.posterCaption)}</figcaption>
</figure>
<div class="live-text">
<p class="kicker">In your browser</p>
<h2 class="h" id="live-h">This picture is a HEIC</h2>
<p>${esc(hero.description)}</p>
<p><button class="btn primary demo-open" type="button" id="speed-demo-open" aria-haspopup="dialog">Live speed demo</button></p>
<p class="live-note">${esc(hero.demoNote)}</p>
</div>
</section>`;
}

function pane(id, label, sub, version) {
  return `<section class="demo-pane" data-decoder="${esc(id)}" data-label="${esc(`${label} ${version}`)}" aria-labelledby="pane-${esc(id)}">
<h3 class="h" id="pane-${esc(id)}">${esc(label)} <span class="chip ver">${esc(version)}</span></h3>
<p class="demo-sub">${esc(sub)}</p>
<div class="demo-img"><canvas width="4" height="3" role="img" aria-label="${esc(`The image as ${label} decoded it`)}"></canvas></div>
<dl>
<div><dt>download + start-up</dt><dd data-f="start">–</dd></div>
<div><dt>first decode</dt><dd data-f="first">–</dd></div>
<div><dt>decode, median of <span data-f="n">0</span> warm runs</dt><dd data-f="median">–</dd></div>
</dl>
</section>`;
}

export function dialogHtml({ competitor: c, heicRsVersion, images }) {
  const radios = images.map((im, i) => `<label><input type="radio" name="demo-image" value="${esc(im.url)}"${i === 0 ? ' checked' : ''}> ${esc(im.label)}</label>`);
  return `<dialog id="speed-demo" class="glass demo" role="dialog" aria-modal="true" aria-labelledby="speed-demo-h" aria-describedby="speed-demo-how">
<div class="demo-head"><h2 class="h" id="speed-demo-h">Live speed demo</h2>` +
`<button class="segbtn" type="button" data-demo-close aria-label="Close the speed demo">${X_ICON}</button></div>
<p id="speed-demo-how">Two decoders turn the same HEIC file into pixels: measured on your device, one at a time, same file, in a random order each round, each in its own Web Worker. Download + start-up is fetching, compiling and starting the decoder; decode is HEIC bytes to RGBA pixels.</p>
<fieldset class="demo-pick"><legend>Image</legend>${radios.join('')}</fieldset>
<div class="demo-panes">
${pane(c.name, c.name, 'libheif compiled to WebAssembly', c.version)}
${pane('heic-rs', 'heic-rs', 'pure Rust compiled to WebAssembly', heicRsVersion)}
</div>
<p class="demo-status" role="status" data-demo-status></p>
<p class="demo-actions"><button class="btn primary" type="button" data-demo-again disabled>Run again</button>` +
`<button class="btn ghost glass" type="button" data-demo-close>Close</button></p>
<p class="demo-foot">${esc(c.name)} ${esc(c.version)} is published by its authors under ${esc(c.license)} and is served here unmodified, as a separate file, from its npm package: ` +
`<a href="/demo/${esc(c.licenseServedAs)}">its licence</a> · <a href="${esc(c.source)}">its source</a> · <a href="${esc(c.upstream)}">libheif's source</a>.</p>
</dialog>`;
}

// Runs as an inline module (admitted by its hash). The hero decodes after the load event; the
// dialog's code loads on the first click, never before.
export function bootScript() {
  return "const f=document.getElementById('live-hero'),d=document.getElementById('speed-demo'),b=document.getElementById('speed-demo-open');"
    + "b.addEventListener('click',()=>import('/demo/modal.mjs').then((m)=>m.open(d,b)));"
    + "const go=()=>import('/demo/hero.mjs').then((m)=>m.start(f));"
    + "if(document.readyState==='complete')go();else addEventListener('load',go,{once:true});";
}

export const DEMO_CSS = `.live{display:grid;grid-template-columns:minmax(0,1.2fr) minmax(0,1fr);gap:36px;align-items:center;margin-top:28px}
.live-fig{margin:0}
.live-box{position:relative;border-radius:16px;overflow:hidden;border:1px solid var(--line);aspect-ratio:4/3}
.live-box img,.live-box canvas{display:block;width:100%;height:100%}
.live-box canvas{position:absolute;inset:0;opacity:0}
.live-fig.decoded canvas{opacity:1}
.live-fig figcaption{margin-top:12px;color:var(--muted);font-size:15px}
.live-text h2{font-size:34px;margin:6px 0 12px;line-height:1.2}
.live-text p{color:var(--muted)}
.live-note{font-size:15px}
.demo-open{display:none;border:0;cursor:pointer;font:inherit;font-weight:600}
.js .demo-open{display:inline-flex}
.demo{max-width:min(1040px,calc(100vw - 32px));width:100%;max-height:calc(100dvh - 32px);border-radius:24px;padding:28px;color:var(--fg);background:var(--solid)}
.demo::backdrop{background:rgba(8,6,20,.6)}
.demo-head{display:flex;justify-content:space-between;align-items:center;gap:16px}
.demo-head h2{margin:0;font-size:30px}
.demo p{color:var(--muted)}
.demo-pick{border:1px solid var(--line);border-radius:14px;padding:10px 16px;display:flex;flex-wrap:wrap;gap:8px 24px}
.demo-pick legend{padding:0 6px;color:var(--muted);font-size:14px}
.demo-pick label{display:inline-flex;align-items:center;gap:8px;min-height:44px;cursor:pointer}
.demo-pick input{width:20px;height:20px;accent-color:var(--accent)}
.demo-panes{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:20px;margin-top:18px}
.demo-pane{border:1px solid var(--line);border-radius:18px;padding:18px;background:var(--glass)}
.demo-pane h3{margin:0;font-size:22px;display:flex;align-items:center;gap:10px}
.demo-sub{margin:4px 0 12px;font-size:15px}
.demo-img{border-radius:12px;overflow:hidden;border:1px solid var(--line);background:var(--code)}
.demo-img canvas{display:block;width:100%;height:auto;opacity:.25}
.demo-pane.painted canvas{opacity:1}
.demo-pane dl{margin:14px 0 0;display:grid;gap:6px}
.demo-pane dl div{display:flex;justify-content:space-between;gap:12px;border-top:1px solid var(--line);padding-top:6px}
.demo-pane dt{color:var(--muted);font-size:15px}
.demo-pane dd{margin:0;font-family:"JetBrains Mono",ui-monospace,monospace;font-weight:600}
.demo-pane.failed dd[data-f="start"]{color:var(--fg);font-family:inherit;font-weight:400}
.demo-status{min-height:1.65em;margin:16px 0 0}
.demo-actions{display:flex;gap:12px;flex-wrap:wrap}
.demo-actions .btn{border:0;cursor:pointer;font:inherit;font-weight:600}
.demo-actions .btn:disabled{opacity:.55;cursor:default}
.demo-foot{font-size:14px;border-top:1px solid var(--line);padding-top:12px;margin-bottom:0}
@media (max-width:960px){.live{grid-template-columns:minmax(0,1fr)}}
@media (max-width:720px){.demo{padding:18px}.demo-panes{grid-template-columns:minmax(0,1fr)}.demo-head h2{font-size:24px}}`;
