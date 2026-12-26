import { type Accessor, batch, computed, type Signal, signal } from "nsh";
import { StudioListener } from "kuroko/studio";

import { remember, settings } from "../settings";
import { complain } from "../ui";
import { t } from "../words";

/** The part of a piece that repeats, in seconds. */
export interface Loop {
  start: number;
  end: number | null;
}

/** What comes with a sound that is played. */
export interface Hearing {
  /** It repeats, as the game does it: all of it, or `loop`. */
  repeats?: boolean;
  loop?: Loop | null;
  /** The files around it, to go through. */
  among?: () => readonly string[];
}

interface Place {
  position: number;
  length: number;
  paused: boolean;
}

/** How often the place is looked at, in milliseconds. */
const TICK = 100;
/** How long before the end of the loop its seam is gone to, in seconds. */
const BEFORE = 3;

/** Between hearing 0 and 1, as the mixer of the game does it. */
const amplitude = (volume: number) => volume * volume;

/**
 * Plays the sounds of a game by themselves, one at a time and only when they are asked for. Nothing of it reaches the
 * mix of the game.
 */
export class Listener {
  readonly #native: StudioListener;
  readonly #heard = signal<string | null>(null);
  readonly #place = signal<Place>({ position: 0, length: 0, paused: false });
  readonly #repeats = signal(false);
  readonly #loop = signal<Loop | null>(null);
  readonly #muted = signal(false);
  /** It is heard together with the rehearsal, which is silent otherwise. */
  readonly mixed: Signal<boolean> = signal(false);
  #among: () => readonly string[] = () => [];
  #ticking: ReturnType<typeof setInterval> | undefined;
  /** Counts what was played: what an earlier one says later is not about this one. */
  #turn = 0;

  constructor(folder: string) {
    this.#native = new StudioListener(folder);
  }

  /** The file that is heard, or waits. */
  get heard(): Accessor<string | null> {
    return this.#heard;
  }
  /** Where it is, in seconds. */
  readonly position: Accessor<number> = computed(() => this.#place().position);
  /** How long it is; 0 while that is not known. */
  readonly whole: Accessor<number> = computed(() => this.#place().length);
  readonly paused: Accessor<boolean> = computed(() => this.#place().paused);
  get repeats(): Accessor<boolean> {
    return this.#repeats;
  }
  get loop(): Accessor<Loop | null> {
    return this.#loop;
  }
  get muted(): Accessor<boolean> {
    return this.#muted;
  }
  /** How loud sounds are here, from 0 to 1. */
  volume(): number {
    return settings().loudness;
  }

  /** Plays `file`, or stops it. */
  toggle(file: string, hearing: Hearing = {}): void {
    if (this.#heard() === file) this.stop();
    else this.play(file, hearing);
  }

  /** Plays `file` from its start, in place of what is heard. */
  play(file: string, { repeats = false, loop = null, among }: Hearing = {}): void {
    const turn = ++this.#turn;
    if (among !== undefined) this.#among = among;
    else if (!this.#around().includes(file)) this.#among = () => [];
    batch(() => {
      this.#heard.set(file);
      this.#place.set({ position: 0, length: 0, paused: false });
      this.#repeats.set(repeats);
      this.#loop.set(loop);
    });
    this.#loud();
    clearInterval(this.#ticking);
    this.#ticking = setInterval(() => this.#look(), TICK);
    this.#native
      .hear(file, repeats, loop?.start ?? null, loop?.end ?? null)
      // Another one that came in its place goes on.
      .then(() => this.#turn === turn && this.#over())
      .catch((error: unknown) => {
        if (this.#turn !== turn) return;
        this.#over();
        complain(t("It cannot be heard"), error);
      });
    queueMicrotask(() => this.#look());
  }

  /** From the start again. */
  again(): void {
    const file = this.#heard();
    if (file !== null) this.play(file, { repeats: this.#repeats(), loop: this.#loop(), among: this.#among });
  }

  pause(on: boolean): void {
    if (this.#heard() === null) return;
    this.#native.pause(on);
    this.#place.update((place) => ({ ...place, paused: on }));
  }

  /** Goes to a place, in seconds. */
  seek(position: number): void {
    if (this.#heard() === null) return;
    this.#native.seek(position);
    this.#place.update((place) => ({ ...place, position }));
  }

  /** Has it repeat, or play to its end. */
  repeat(on: boolean): void {
    if (this.#heard() === null) return;
    this.#repeats.set(on);
    this.#native.repeat(on, this.#loop()?.start ?? null, this.#loop()?.end ?? null);
  }

  /** Goes to where the loop begins again, a little before it. */
  seam(): void {
    const loop = this.#loop();
    if (loop === null) return;
    if (!this.#repeats()) this.repeat(true);
    this.seek(Math.max(loop.start, (loop.end ?? this.whole()) - BEFORE));
    if (this.paused()) this.pause(false);
  }

  mute(on: boolean): void {
    this.#muted.set(on);
    this.#loud();
  }

  setVolume(volume: number): void {
    remember({ loudness: volume });
    this.#muted.set(false);
    this.#loud();
  }

  /** The one `by` further on among those around it; `null` at an end. */
  beside(by: 1 | -1): string | null {
    const around = this.#around();
    const at = around.indexOf(this.#heard() ?? "");
    return at < 0 ? null : (around[at + by] ?? null);
  }

  stop(): void {
    if (this.#heard() === null) return;
    this.#turn += 1;
    this.#over();
    this.#native.stop();
  }

  /** How long `file` is, in seconds; `null` when it does not say. */
  length(file: string): Promise<number | null> {
    return this.#native.length(file);
  }

  close(): void {
    this.stop();
    this.#native.dispose();
  }

  #around(): readonly string[] {
    return this.#among();
  }

  #loud(): void {
    this.#native.loud(this.#muted() ? 0 : amplitude(this.volume()));
  }

  #look(): void {
    if (this.#heard() === null) return;
    const place = this.#native.place() as Place | null;
    if (place !== null) this.#place.set(place);
  }

  #over(): void {
    clearInterval(this.#ticking);
    batch(() => {
      this.#heard.set(null);
      this.mixed.set(false);
    });
  }
}
