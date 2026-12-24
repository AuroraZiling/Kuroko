import { batch } from "nsh";

/** A moment of a stage, in seconds. */
export interface Moment {
  now: number;
  /** The clock of what moves by itself. It stands still while the stage is paused, as under a menu. */
  alive: number;
}

/**
 * Takes something to a moment. Returns when it has to be asked again: `true` with the next picture, a time of the
 * clock `alive`, or `null` once it stays as it is.
 */
export type Step = (at: Moment) => true | number | null;

/** What moves the parts of a stage that native animations cannot: one loop for all of them, and none once they rest. */
export class Pulse {
  readonly #steps = new Set<Step>();
  /** Since when it stands still, or for how long it has so far. */
  #since: number | null;
  #stood = performance.now() / 1000;
  #frame: number | undefined;
  #timer: number | undefined;

  constructor(paused: boolean) {
    this.#since = paused ? this.#stood : null;
  }

  get moment(): Moment {
    const now = performance.now() / 1000;
    return { now, alive: (this.#since ?? now) - this.#stood };
  }

  pause(paused: boolean): void {
    const now = performance.now() / 1000;
    if (paused === (this.#since !== null)) return;
    if (this.#since !== null) this.#stood += now - this.#since;
    this.#since = paused ? now : null;
    this.beat();
  }

  /** Lets `step` take part. What comes back ends that. */
  join(step: Step): () => void {
    this.#steps.add(step);
    return () => this.#steps.delete(step);
  }

  /** Something changed: everything takes the place it has now. */
  beat(): void {
    this.stop();
    const at = this.moment;
    let soon = false;
    let next = Infinity;
    batch(() => {
      for (const step of this.#steps) {
        const until = step(at);
        if (until === true) soon = true;
        else if (until !== null && this.#since === null) next = Math.min(next, until);
      }
    });
    const left = (next - at.alive) * 1000;
    // A timer may be early by a fraction, and late by a picture.
    if (soon || left < 20) this.#frame = requestAnimationFrame(() => this.beat());
    else if (left < Infinity) this.#timer = setTimeout(() => this.beat(), left);
  }

  stop(): void {
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    clearTimeout(this.#timer);
    this.#frame = this.#timer = undefined;
  }
}
