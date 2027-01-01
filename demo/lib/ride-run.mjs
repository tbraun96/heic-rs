// Plays the ride: both decoders at once for a while, then each alone on the same pictures in
// random order, which is the figure shown, because workers running together share the machine.
// `ask(decoder, picture)` decodes one picture and resolves to the worker's reply.
import { Meter, RACE_MS, aloneCount, aloneRounds, rate } from './ride.mjs';
import { shuffled } from './stats.mjs';

export class RideRun {
  constructor({ decoders, pictures, ask, transport, random, onFrame, onTurn, onFail }) {
    Object.assign(this, { decoders, pictures, ask, transport, random, onFrame, onTurn, onFail });
    this.meters = new Map(decoders.map((d) => [d, new Meter()]));
    this.failed = new Set();
  }

  working() {
    return this.decoders.filter((d) => !this.failed.has(d));
  }

  // One picture; null once stopped or failed.
  async step(decoder, picture, meter) {
    if (!(await this.transport.ready())) return null;
    try {
      const reply = await this.ask(decoder, picture);
      if (this.transport.stopped) {
        reply.bitmap?.close();
        return null;
      }
      meter.add(this.transport.elapsed());
      this.onFrame(decoder, reply, meter);
      return reply;
    } catch (error) {
      this.failed.add(decoder);
      this.onFail(decoder, error);
      return null;
    }
  }

  /** Side by side, each at its own pace, round and round the clip, for `ms` of playing. */
  async race(ms = RACE_MS) {
    const end = this.transport.elapsed() + ms;
    await Promise.all(this.working().map(async (decoder) => {
      const meter = this.meters.get(decoder);
      do {
        if (!(await this.step(decoder, meter.done % this.pictures, meter))) return;
      } while (this.transport.elapsed() < end);
    }));
  }

  /** Each alone on the same pictures. Map of decoder to pictures per second, or null if stopped. */
  async alone() {
    const decoders = this.working();
    const slowest = Math.min(...decoders.map((d) => this.meters.get(d).fps() ?? 0));
    const decodeMs = new Map(decoders.map((d) => [d, []]));
    for (const round of aloneRounds(aloneCount(slowest, this.pictures), this.pictures)) {
      for (const decoder of shuffled(decoders, this.random)) {
        if (this.failed.has(decoder)) continue;
        this.onTurn(decoder);
        const meter = new Meter();
        for (const picture of round) {
          const reply = await this.step(decoder, picture, meter);
          if (reply) decodeMs.get(decoder).push(reply.decodeMs);
          else if (this.transport.stopped) return null;
          else break;
        }
      }
    }
    return new Map(this.working().map((d) => [d, rate(decodeMs.get(d))]));
  }
}
