// The live hero as HTML, and the inline boot script. Pure. `spec` comes from demo/lib/addon.mjs.
export const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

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

// Runs as an inline module (admitted by its hash). The hero decodes after the load event; the
// dialog's code loads on the first click, never before.
export function bootScript() {
  return "const f=document.getElementById('live-hero'),d=document.getElementById('speed-demo'),b=document.getElementById('speed-demo-open');"
    + "b.addEventListener('click',()=>import('/demo/modal.mjs').then((m)=>m.open(d,b)));"
    + "const go=()=>import('/demo/hero.mjs').then((m)=>m.start(f));"
    + "if(document.readyState==='complete')go();else addEventListener('load',go,{once:true});";
}
