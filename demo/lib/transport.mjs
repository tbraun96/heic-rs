// Play, pause and stop for the ride, and its clock, which stands still while paused. It is held
// while any reason holds it (the visitor's button, a hidden tab). `now()` is a clock in ms.

export class Transport {
  constructor(now) {
    this.now = now;
    this.holds = new Set();
    this.stopped = false;
    this.before = 0;
    this.since = now();
    this.waiting = [];
  }

  get held() {
    return this.holds.size > 0;
  }

  /** Milliseconds played, without the pauses. */
  elapsed() {
    return this.before + (this.held ? 0 : this.now() - this.since);
  }

  hold(reason) {
    this.before = this.elapsed();
    this.since = this.now();
    this.holds.add(reason);
  }

  release(reason) {
    if (!this.holds.delete(reason) || this.held) return;
    this.since = this.now();
    this.wake();
  }

  stop() {
    this.stopped = true;
    this.wake();
  }

  wake() {
    for (const resolve of this.waiting.splice(0)) resolve(!this.stopped);
  }

  /** Resolves to true when the next picture may be decoded, to false once stopped. */
  ready() {
    if (this.stopped || !this.held) return Promise.resolve(!this.stopped);
    return new Promise((resolve) => this.waiting.push(resolve));
  }
}
