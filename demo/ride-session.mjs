// The mountain bike ride in the speed demo: two workers decode the same HEIC pictures at the same
// time and the dialog paints each as it arrives, then each is measured alone (lib/ride-run.mjs).
import { splitPack } from './lib/pack.mjs';
import { RideRun } from './lib/ride-run.mjs';
import { formatFps, loadingText, verdict } from './lib/ride.mjs';
import { spawn } from './lib/spawn.mjs';
import { Transport } from './lib/transport.mjs';

const FPS_EVERY_MS = 250;
const now = () => performance.now();

export class RideSession {
  constructor(dialog) {
    this.dialog = dialog;
    this.view = dialog.querySelector('.ride');
    this.panes = new Map([...this.view.querySelectorAll('[data-decoder]')].map((p) => [p.dataset.decoder, p]));
    this.progress = dialog.querySelector('progress');
    this.toggleButton = dialog.querySelector('[data-demo-toggle]');
    this.workers = new Map();
    this.stopped = false;
    this.finished = false;
    this.transport = new Transport(now);
    this.onVisibility = () => this.transport[document.hidden ? 'hold' : 'release']('hidden');
    document.addEventListener('visibilitychange', this.onVisibility);
    dialog.querySelector('[data-demo-again]').disabled = false;
  }

  start() {
    this.running = this.begin();
  }

  async begin() {
    this.reset();
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) this.transport.hold('visitor');
    this.label();
    this.say('headline', 'Two decoders, the same pictures, on your device.');
    try {
      const pictures = await this.load();
      if (this.stopped) return;
      this.pictures = pictures;
      this.say('status', 'Starting both decoders.');
      this.progress.removeAttribute('value');
      await Promise.all([...this.panes.keys()].map(async (decoder) => {
        this.workers.set(decoder, spawn(decoder));
        await this.ask(decoder, 0).then((reply) => this.paint(decoder, reply), (error) => this.fail(decoder, error));
      }));
    } catch (error) {
      if (!this.stopped) this.say('status', `The demo could not load: ${error.message}. "Run again" tries once more.`);
      this.finished = true;
      this.label();
      return;
    } finally {
      this.progress.hidden = true;
    }
    if (!this.stopped) await this.run();
  }

  // The pictures, with the progress of the download.
  async load() {
    const { pack, bytes } = this.view.dataset;
    const total = Number(bytes);
    this.progress.hidden = false;
    this.progress.max = total;
    const response = await fetch(pack);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const out = new Uint8Array(total);
    let got = 0;
    const reader = response.body.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (this.stopped) return reader.cancel();
      if (got + value.length > total) throw new Error('the pictures did not arrive whole');
      out.set(value, got);
      got += value.length;
      this.progress.value = got;
      this.say('status', loadingText(got, total));
    }
    return splitPack(out.subarray(0, got));
  }

  ask(decoder, picture) {
    const worker = this.workers.get(decoder);
    return new Promise((resolve, reject) => {
      worker.onmessage = ({ data }) => (data.ok ? resolve(data) : reject(new Error(data.error)));
      worker.onerror = (e) => reject(new Error(e.message || 'the decoder did not start'));
      worker.postMessage({ bytes: this.pictures[picture].slice(), wantPixels: false, wantBitmap: true, fresh: false });
    });
  }

  newRun() {
    this.shown = new Map();
    return new RideRun({
      decoders: [...this.panes.keys()].filter((d) => !this.panes.get(d).classList.contains('failed')),
      pictures: this.pictures.length, transport: this.transport, random: Math.random,
      ask: (d, i) => this.ask(d, i),
      onFrame: (d, reply, meter) => this.frame(d, reply, meter),
      onTurn: (d) => this.turn(d),
      onFail: (d, error) => this.fail(d, error),
    });
  }

  async run() {
    const ride = this.newRun();
    this.finished = false;
    this.label();
    this.racing = true;
    if (ride.decoders.length === 2) this.say('headline', 'Side by side: each paints a picture as soon as it has decoded it.');
    this.say('status', 'Both decoders are running at once and share this device.');
    await ride.race();
    this.racing = false;
    if (this.transport.stopped) return;
    this.say('headline', 'Now each alone, in turns.');
    this.say('status', 'Measuring: while one decodes, the other rests.');
    const alone = await ride.alone();
    if (alone !== null) this.finish(alone);
  }

  finish(alone) {
    this.finished = true;
    this.rest();
    const result = [...this.panes.keys()].filter((d) => alone.has(d)).map((d) => ({ name: d, fps: alone.get(d) }));
    for (const { name, fps } of result) this.field(name, 'alone', formatFps(fps));
    if (result.length === 2) this.say('headline', verdict(...result));
    this.say('status', result.length === 0 ? 'Done. Neither decoder ran on this browser.' : 'Done. Each decoder was measured alone on the same pictures, in random order. "Play" runs them side by side again.');
    this.label();
  }

  // After the result: side by side again, round and round, until paused.
  async replay() {
    const ride = this.newRun();
    this.finished = false;
    this.racing = true;
    this.label();
    this.say('status', 'Playing side by side until you pause. The figures above were measured with each decoder alone.');
    await ride.race(Infinity);
  }

  toggle() {
    if (this.finished && !this.pictures) return void this.again();
    if (this.transport.holds.has('visitor')) this.transport.release('visitor');
    else if (this.finished && this.pictures) this.running = this.replay();
    else this.transport.hold('visitor');
    this.label();
  }

  async again() {
    this.transport.stop();
    await this.running;
    if (this.stopped) return;
    this.transport = new Transport(now);
    if (!this.pictures) return this.start();
    this.reset();
    this.running = this.run();
  }

  stop() {
    this.stopped = true;
    this.transport.stop();
    document.removeEventListener('visibilitychange', this.onVisibility);
    for (const worker of this.workers.values()) worker.terminate();
    this.workers.clear();
    this.pictures = null;
    this.progress.hidden = true;
    // A fresh canvas lets go of the last picture's pixels.
    for (const pane of this.panes.values()) {
      pane.querySelector('canvas').replaceWith(pane.querySelector('canvas').cloneNode());
      pane.classList.remove('painted');
    }
  }

  reset() {
    for (const pane of this.panes.values()) {
      pane.querySelectorAll('[data-f]').forEach((el) => { el.textContent = '–'; });
      if (!this.pictures) pane.classList.remove('failed');
    }
    this.rest();
  }

  // No decoder is running: no current speed, no pane set back.
  rest() {
    for (const [decoder, pane] of this.panes) {
      pane.classList.remove('waiting');
      this.field(decoder, 'now', '–');
    }
  }

  turn(decoder) {
    this.rest();
    for (const [d, pane] of this.panes) pane.classList.toggle('waiting', d !== decoder);
  }

  frame(decoder, reply, meter) {
    this.paint(decoder, reply);
    if (this.racing) this.field(decoder, 'done', String(meter.done));
    const t = now();
    if (t - (this.shown.get(decoder) ?? 0) < FPS_EVERY_MS) return;
    this.shown.set(decoder, t);
    this.field(decoder, 'now', formatFps(meter.fps()));
  }

  paint(decoder, { bitmap }) {
    const pane = this.panes.get(decoder);
    pane.querySelector('canvas').getContext('bitmaprenderer').transferFromImageBitmap(bitmap);
    pane.classList.add('painted');
  }

  fail(decoder, error) {
    if (this.stopped) return;
    this.panes.get(decoder).classList.add('failed');
    this.say('headline', `${this.panes.get(decoder).dataset.label} failed on this browser (${error.message}), so there is no comparison to show.`);
  }

  field(decoder, field, text) {
    this.panes.get(decoder).querySelector(`[data-f="${field}"]`).textContent = text;
  }

  say(where, text) {
    this.dialog.querySelector(`[data-demo-${where}]`).textContent = text;
  }

  label() {
    this.toggleButton.textContent = this.finished || this.transport.holds.has('visitor') ? 'Play' : 'Pause';
  }
}
