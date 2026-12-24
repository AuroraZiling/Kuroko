import { type Accessor, batch, type Signal, signal } from "nsh";

import type { TextMark, TextRun } from "./runtime/protocol";
import { type Beat, timeline, type Unit, units } from "./text";

export interface TypewriterOptions {
  /** Characters per second; 0 shows text at once. Read before each character, so a change applies at once. */
  speed: () => number;
  /** The next staging mark is reached; returns how long the text waits for it, in milliseconds. */
  onCue: () => number;
  /** Everything is shown. */
  onDone: () => void;
}

/** The longest time one tick waits, so that a changed speed is noticed. */
const TICK_MS = 100;

/**
 * Reveals one line. Each unit has a signal of its own, so that a step touches only the characters that appear; the
 * line itself is laid out once.
 */
export class Typewriter {
  readonly runs: readonly TextRun[];
  readonly units: readonly Unit[];
  readonly #shown: Signal<boolean>[];
  readonly #beats: readonly Beat[];
  readonly #options: TypewriterOptions;
  readonly #state = signal<"typing" | "waiting" | "done">("typing");
  readonly #written = signal(0);
  #next = 0;
  /** When the next step is due, on the clock of `performance.now()`. */
  #due = 0;
  #timer: number | undefined;

  constructor(runs: readonly TextRun[], marks: readonly TextMark[], options: TypewriterOptions) {
    this.runs = runs;
    this.units = units(runs);
    this.#shown = this.units.map(() => signal(false));
    this.#beats = timeline(this.units, marks);
    this.#options = options;
  }

  /** `waiting`: at a pause that only the player ends. */
  get state(): Accessor<"typing" | "waiting" | "done"> {
    return this.#state;
  }

  /** How many units were written so far, one after another. Those that show at once do not count. */
  get written(): Accessor<number> {
    return this.#written;
  }

  /** Whether the unit at `index` is shown. */
  shown(index: number): boolean {
    return this.#shown[index]?.() ?? true;
  }

  start(): void {
    this.#due = performance.now();
    this.#step();
  }

  /** Goes on from a pause that waits for the player. */
  resume(): void {
    if (this.#state() !== "waiting") return;
    this.#state.set("typing");
    this.start();
  }

  /** Shows everything, passing over what marks are left. */
  finish(): void {
    this.stop();
    batch(() => {
      for (const shown of this.#shown) shown.set(true);
      this.#state.set("done");
    });
  }

  /** Ends the timer; for a line that is left. */
  stop(): void {
    clearTimeout(this.#timer);
    this.#timer = undefined;
  }

  #step(): void {
    const now = performance.now();
    let done = false;
    batch(() => {
      while (this.#due <= now) {
        const beat = this.#beats[this.#next];
        if (beat === undefined) {
          done = true;
          return;
        }
        this.#next += 1;
        if (beat.do === "show") {
          this.#shown[beat.unit]!.set(true);
          const speed = this.#options.speed();
          if (speed > 0) {
            this.#written.set(beat.unit + 1);
            this.#due += (beat.ms * 1000) / speed;
          }
        } else if (beat.do === "cue") {
          this.#due += this.#options.onCue();
        } else if (beat.ms === null) {
          this.#state.set("waiting");
          return;
        } else {
          this.#due += beat.ms;
        }
      }
    });
    if (done) {
      this.#state.set("done");
      this.#options.onDone();
    } else if (this.#state() === "typing") {
      // Timers count whole milliseconds: a fraction would fire at once, before the step is due.
      this.#timer = setTimeout(() => this.#step(), Math.ceil(Math.min(this.#due - now, TICK_MS)));
    }
  }
}
