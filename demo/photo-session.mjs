// The photo comparison in the speed demo. Both decoders run on the visitor's device, one at a time,
// in random order, each in its own worker, on the same file. Everything it shows is read from the
// dialog's markup (lib/markup.mjs) or measured.
import { Runner } from './lib/runner.mjs';
import { spawn } from './lib/spawn.mjs';
import { median, formatMs } from './lib/stats.mjs';

const WARM_RUNS = 5;

export class PhotoSession {
  constructor(dialog) {
    this.dialog = dialog;
    this.panes = new Map([...dialog.querySelectorAll('.photo [data-decoder]')].map((p) => [p.dataset.decoder, p]));
    this.runner = new Runner({ decoders: [...this.panes.keys()], spawn, now: () => performance.now(), random: Math.random });
    this.bytes = new Map();
    this.warm = new Map();
    this.warmUrl = null;
    this.failed = new Set();
    this.stopped = false;
    for (const pane of this.panes.values()) {
      pane.querySelectorAll('[data-f]').forEach((el) => { el.textContent = '–'; });
      pane.classList.remove('painted', 'failed');
    }
  }

  stop() {
    this.stopped = true;
    this.runner.close();
  }

  label(decoder) {
    return this.panes.get(decoder).dataset.label;
  }

  say(text) {
    this.dialog.querySelector('[data-demo-status]').textContent = text;
  }

  busy(on) {
    this.dialog.querySelector('[data-demo-again]').disabled = on;
  }

  image() {
    return this.dialog.querySelector('input[name="demo-image"]:checked').value;
  }

  async load(url) {
    if (!this.bytes.has(url)) this.bytes.set(url, new Uint8Array(await (await fetch(url)).arrayBuffer()));
    return this.bytes.get(url);
  }

  async start() {
    this.busy(true);
    try {
      const bytes = await this.load(this.image());
      const order = this.runner.order();
      this.say(`Downloading and starting each decoder in turn: ${order.map((d) => this.label(d)).join(', then ')}.`);
      for (const decoder of order) {
        if (this.stopped) return;
        try {
          const r = await this.runner.cold(decoder, bytes, true);
          this.show(decoder, 'start', r.coldMs - r.decodeMs);
          this.show(decoder, 'first', r.decodeMs);
          this.paint(decoder, r);
        } catch (error) {
          this.fail(decoder, error);
        }
      }
      await this.warmRuns(bytes, true);
    } finally {
      if (!this.stopped) this.busy(false);
    }
  }

  async again() {
    if (this.stopped) return;
    this.busy(true);
    try {
      await this.warmRuns(await this.load(this.image()), false);
    } finally {
      if (!this.stopped) this.busy(false);
    }
  }

  async warmRuns(bytes, reset) {
    const url = this.image();
    if (reset || this.warmUrl !== url) {
      this.warmUrl = url;
      this.warm = new Map();
      for (const d of this.panes.keys()) this.panes.get(d).classList.remove('painted');
    }
    for (let i = 0; i < WARM_RUNS; i++) {
      for (const decoder of this.runner.order()) {
        if (this.stopped) return;
        if (this.failed.has(decoder)) continue;
        this.say(`Warm run ${i + 1} of ${WARM_RUNS}: ${this.label(decoder)}.`);
        const pane = this.panes.get(decoder);
        const r = await this.runner.warm(decoder, bytes, !pane.classList.contains('painted'));
        this.paint(decoder, r);
        const runs = [...(this.warm.get(decoder) ?? []), r.decodeMs];
        this.warm.set(decoder, runs);
        this.show(decoder, 'median', median(runs));
        pane.querySelector('[data-f="n"]').textContent = String(runs.length);
      }
    }
    const done = [...this.panes.keys()].filter((d) => !this.failed.has(d))
      .map((d) => `${this.label(d)} ${formatMs(median(this.warm.get(d)))} ms`);
    this.say(`Done. Median warm decode: ${done.join(', ')}.`);
  }

  show(decoder, field, ms) {
    this.panes.get(decoder).querySelector(`[data-f="${field}"]`).textContent = `${formatMs(ms)} ms`;
  }

  paint(decoder, r) {
    if (!r.rgba) return;
    const pane = this.panes.get(decoder);
    const canvas = pane.querySelector('canvas');
    canvas.width = r.width;
    canvas.height = r.height;
    const pixels = new Uint8ClampedArray(r.rgba.buffer, r.rgba.byteOffset, r.rgba.byteLength);
    canvas.getContext('2d').putImageData(new ImageData(pixels, r.width, r.height), 0, 0);
    pane.classList.add('painted');
  }

  fail(decoder, error) {
    this.failed.add(decoder);
    const pane = this.panes.get(decoder);
    pane.classList.add('failed');
    pane.querySelector('[data-f="start"]').textContent = `failed: ${error.message}`;
  }
}
