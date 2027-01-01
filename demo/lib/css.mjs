// The live hero's and the speed demo's styles; they join the page's one inline stylesheet.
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
.demo{max-width:min(1040px,calc(100vw - 32px));width:100%;max-height:calc(100dvh - 32px);border-radius:24px;padding:28px;color:var(--ink)}
.gh .demo{background:var(--surface-solid);-webkit-backdrop-filter:none;backdrop-filter:none}
.demo::backdrop{background:rgba(8,6,20,.6)}
.demo-head{display:flex;justify-content:space-between;align-items:center;gap:16px}
.demo-head h2{margin:0;font-size:30px}
.demo [hidden]{display:none!important}
.demo p{color:var(--muted);margin:14px 0 0}
.demo-pick{border:1px solid var(--line);border-radius:14px;padding:10px 16px;display:flex;flex-wrap:wrap;gap:8px 24px}
.demo-pick legend{padding:0 6px;color:var(--muted);font-size:14px}
.demo-pick label{display:inline-flex;align-items:center;gap:8px;min-height:44px;cursor:pointer}
.demo-pick input{width:20px;height:20px;accent-color:var(--accent)}
.demo-panes{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:20px;margin-top:18px}
.demo-pane{border:1px solid var(--line);border-radius:18px;padding:18px;background:var(--glass)}
.demo-pane h3{margin:0;font-size:22px;display:flex;align-items:center;gap:10px}
.demo .demo-sub{margin:4px 0 12px;font-size:15px}
.demo-img{border-radius:12px;overflow:hidden;border:1px solid var(--line);background:var(--code)}
.demo-img canvas{display:block;width:100%;height:auto;opacity:.25}
.demo-pane.painted canvas{opacity:1}
.demo-pane dl{margin:14px 0 0;display:grid;gap:6px}
.demo-pane dl div{display:flex;justify-content:space-between;gap:12px;border-top:1px solid var(--line);padding-top:6px}
.demo-pane dt{color:var(--muted);font-size:15px}
.demo-pane dd{margin:0;font-family:"JetBrains Mono",ui-monospace,monospace;font-weight:600}
.demo-pane.failed dd[data-f="start"]{color:var(--ink);font-family:inherit;font-weight:400}
.demo-status{min-height:1.65em}
.demo-actions{display:flex;gap:12px;flex-wrap:wrap}
.demo-actions .btn{border:0;cursor:pointer;font:inherit;font-weight:600}
.demo-actions .btn:disabled{opacity:.55;cursor:default}
.demo-foot{font-size:14px;border-top:1px solid var(--line);padding-top:12px;margin-bottom:0}
.demo .ride-headline{min-height:3em;color:var(--ink);font-size:19px;font-weight:600;line-height:1.5}
.ride .demo-panes{margin-top:8px}
.ride .demo-img canvas{aspect-ratio:16/9;height:auto}
.demo-pane.painted.waiting canvas{opacity:.35}
.demo-pane dl.ride-stats{grid-template-columns:repeat(3,minmax(0,1fr));gap:12px}
.demo-pane dl.ride-stats div{flex-direction:column-reverse;justify-content:flex-end;gap:2px}
.ride-stats dt{line-height:1.3}
.ride-stats dd{font-size:22px;font-variant-numeric:tabular-nums}
.demo-progress{display:block;width:100%;height:8px;margin-top:16px;accent-color:var(--accent)}
.demo-progress[hidden]{display:block!important;visibility:hidden}
.demo-actions .btn{min-width:7.5em;justify-content:center}
@media (prefers-reduced-motion:no-preference){
.demo[open]{animation:demo-in .55s cubic-bezier(.2,.7,.2,1)}
.demo[open]::backdrop{animation:demo-fade .55s ease-out}
.demo-img canvas{transition:opacity .4s ease-out}}
@keyframes demo-in{from{opacity:0;transform:translateY(18px)}}
@keyframes demo-fade{from{opacity:0}}
@media (max-width:960px){.live{grid-template-columns:minmax(0,1fr)}}
@media (max-width:720px){.demo{padding:18px}.demo-panes{grid-template-columns:minmax(0,1fr)}.demo-head h2{font-size:24px}
.demo-pick{border:0;padding:0;margin:4px 0 0;gap:0 14px}.demo-pick legend,.demo-pick .wide{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)}
.demo-pick label{font-size:14px;gap:6px}
.demo .ride-headline{font-size:16px;line-height:1.4;min-height:4.2em;margin-top:4px}
.ride .demo-panes{gap:10px}.ride .demo-pane{padding:10px 12px}.ride .demo-sub{display:none}.ride .demo-pane h3{font-size:18px;margin-bottom:6px}
.demo-pane dl.ride-stats{margin-top:6px}.ride-stats dt{font-size:13px}.ride-stats dd{font-size:18px}
.demo-status{min-height:5em}}`;
