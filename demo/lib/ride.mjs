// The ride's numbers and words: how long it plays, which pictures are measured, frames per second
// and the sentence the visitor reads. Pure: no clock, no DOM.
import { median } from './stats.mjs';

export const RACE_MS = 8000; // both decoders side by side
const ALONE_MS = 2500; // one pass over the measured pictures: about this long for the slower decoder
const MIN_ALONE = 4;
const PASSES = 2;
const WINDOW_MS = 1000; // "frames per second now" looks back this far
const EQUAL_WITHIN = 0.03; // a difference under 3% is called equal

/** Frames per second over the last second of a clock that stands still while paused. */
export class Meter {
  constructor() {
    this.times = [];
    this.done = 0;
  }

  add(t) {
    this.done += 1;
    this.times.push(t);
    while (this.times.length > 2 && this.times[1] <= t - WINDOW_MS) this.times.shift();
  }

  /** null until two frames are in. */
  fps() {
    const first = this.times[0];
    const last = this.times[this.times.length - 1];
    return this.times.length < 2 || last === first ? null : ((this.times.length - 1) * 1000) / (last - first);
  }
}

/** How many pictures each decoder is measured on alone: fewer on a slow device, never more than there are. */
export function aloneCount(slowestFps, pictures) {
  return Math.min(pictures, Math.max(MIN_ALONE, Math.floor((slowestFps * ALONE_MS) / 1000)));
}

/**
 * `count` picture numbers spread evenly over the clip, in two halves, each measured twice. The
 * decoders take turns round by round, so a moment when the device is busy does not hit only one.
 */
export function aloneRounds(count, pictures) {
  const spread = Array.from({ length: count }, (_, i) => Math.floor((i * pictures) / count));
  const halves = [0, 1].map((half) => spread.filter((_, i) => i % 2 === half));
  return Array.from({ length: PASSES }, () => halves).flat();
}

/** Pictures per second at the median decode time, which one stall does not move. */
export function rate(decodeMs) {
  return 1000 / median(decodeMs);
}

export function formatFps(fps) {
  return fps === null ? '–' : fps.toFixed(fps < 100 ? 1 : 0);
}

const times = (ratio) => ratio.toFixed(ratio < 2 ? 2 : 1);

/** The result in one sentence. `ours` and `theirs` are { name, fps }; whoever is faster is named as faster. */
export function verdict(ours, theirs) {
  const ratio = ours.fps / theirs.fps;
  const figures = `${formatFps(ours.fps)} against ${formatFps(theirs.fps)} pictures per second`;
  if (Math.abs(ratio - 1) < EQUAL_WITHIN) return `On this device the two are about equally fast: ${ours.name} and ${theirs.name} decode ${figures}.`;
  if (ratio > 1) return `On this device ${ours.name} is ${times(ratio)} times as fast as ${theirs.name}: ${figures}.`;
  return `On this device ${ours.name} is slower; ${theirs.name} is ${times(1 / ratio)} times as fast: ${figures} (${ours.name} first).`;
}

const mb = (bytes) => (bytes / 1e6).toFixed(1);
export const loadingText = (got, total) => `Loading the pictures: ${mb(got)} of ${mb(total)} MB.`;
