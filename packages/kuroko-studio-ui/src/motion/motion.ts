import { computed, type Accessor, type Signal, signal, untracked } from "nsh";
import { type CharacterSnapshot, type Keyframes, poseAt, rgb, type Rgb, spritesOf, type StageSnapshot } from "kuroko-player-ui";

import { openStage } from "../arrangement";
import type { Studio } from "../studio";
import { moves, type TrackName } from "./tracks";

/** A movement that is open to be changed. */
export interface Opened {
  name: string;
  /** The line of the script it was opened from makes this one move: the stage after that line is where it ends. */
  from: string | null;
}

/** The key that is chosen. */
export interface Chosen {
  track: TrackName;
  index: number;
}

/** How long the end of a movement stays before it stops, in milliseconds. */
const END_MS = 400;

const hex = (color: Rgb) => `#${color.map((part) => Math.round(part * 255).toString(16).padStart(2, "0")).join("")}`;

/** The color `one` with `other` over it, or taken off it. Of what is black nothing can be taken off. */
function over(one: string | undefined, other: Rgb | null, off = false): string | undefined {
  if (other === null) return one;
  const colors = rgb(one);
  const part = (i: 0 | 1 | 2) => (off ? (other[i] === 0 ? 1 : Math.min(1, colors[i] / other[i])) : colors[i] * other[i]);
  return hex([part(0), part(1), part(2)]);
}

/** Somebody as they were before `keyframes` moved them there. */
function before(now: CharacterSnapshot, keyframes: Keyframes): CharacterSnapshot {
  const end = poseAt(keyframes, keyframes.duration_ms);
  return {
    ...now,
    x: now.x - end.x,
    y: now.y - end.y,
    scale: now.scale / (end.scale || 1),
    rotate: (now.rotate ?? 0) - end.rotate,
    // Nobody knows what was seen of somebody who is gone.
    opacity: end.opacity === null ? now.opacity : end.opacity === 0 ? 1 : Math.min(1, (now.opacity ?? 1) / end.opacity),
    tint: over(now.tint, end.tint, true),
  };
}

function cameraBefore({ zoom, x, y, roll = 0 }: StageSnapshot["camera"], keyframes: Keyframes): StageSnapshot["camera"] {
  const end = poseAt(keyframes, keyframes.duration_ms);
  return { zoom: zoom / (end.scale || 1), x: x - end.x, y: y - end.y, roll: roll - end.rotate };
}

/** Somebody at the moment `ms`. It is written into how they stand: a stage with less motion rests what repeats. */
function at(ms: number, base: CharacterSnapshot, keyframes: Keyframes): CharacterSnapshot {
  const { x, y, scale, rotate, opacity, tint } = poseAt(keyframes, ms);
  return {
    ...base,
    x: base.x + x,
    y: base.y + y,
    scale: base.scale * scale,
    rotate: (base.rotate ?? 0) + rotate,
    opacity: opacity === null ? base.opacity : (base.opacity ?? 1) * opacity,
    tint: over(base.tint, tint),
    animation: keyframes.loop ? undefined : base.animation,
  };
}

function cameraAt(ms: number, { zoom, x, y, roll = 0 }: StageSnapshot["camera"], keyframes: Keyframes): StageSnapshot["camera"] {
  const now = poseAt(keyframes, ms);
  return { zoom: zoom * now.scale, x: x + now.x, y: y + now.y, roll: roll + now.rotate };
}

/** What of a stage is another at the moment `ms` of a movement of `who`; `null` where they are not there. */
export function posed(now: StageSnapshot, who: string, ms: number, keyframes: Keyframes, ended = false): Partial<StageSnapshot> | null {
  if (who === "camera") {
    const base = ended ? cameraBefore(now.camera, keyframes) : now.camera;
    return { camera: cameraAt(ms, base, keyframes), ...(keyframes.loop ? { camera_animation: undefined } : {}) };
  }
  if (!spritesOf(now).some(({ id }) => id === who)) return null;
  const moved = (all: CharacterSnapshot[]) =>
    all.map((other) => (other.id === who ? at(ms, ended ? before(other, keyframes) : other, keyframes) : other));
  return { characters: moved(now.characters), ...(now.props ? { props: moved(now.props) } : {}) };
}

/** The movement that is open below the stage: what of it is chosen, and the moment the stage shows. */
export class Motion {
  readonly #studio: Studio;
  readonly #open = signal<Opened | null>(null);
  /** As it is while a key is dragged. */
  readonly #draft = signal<Keyframes | null>(null);
  readonly #playing = signal(false);
  readonly time = signal(0);
  readonly chosen: Signal<Chosen | null> = signal<Chosen | null>(null);
  /** Who shows it: a character's id, `prop:` and a key, or `camera`. */
  readonly who = signal("camera");
  readonly #past: Keyframes[] = [];
  readonly #future: Keyframes[] = [];
  /** The studio's revision after the last change that was made here. */
  #mine = -1;
  readonly #keyframes: Accessor<Keyframes | null>;
  /** The stage as the script has it. */
  scene: () => StageSnapshot | null = () => null;

  constructor(studio: Studio) {
    this.#studio = studio;
    this.#keyframes = computed(() => {
      const open = this.#open();
      return open && (this.#draft() ?? studio.snapshot().animations[open.name] ?? null);
    });
  }

  get opened(): Accessor<Opened | null> {
    return this.#open;
  }
  /** What is open, as it is now; `null` for nothing, and for a file that cannot be read. */
  get keyframes(): Accessor<Keyframes | null> {
    return this.#keyframes;
  }
  get playing(): Accessor<boolean> {
    return this.#playing;
  }

  /** Opens the movement `name`, shown on `who`: out of a line that makes them move with it, or for whoever is there. */
  open(name: string, who: string | null = null): void {
    const there = untracked(() => this.scene());
    this.stop();
    this.#past.length = this.#future.length = 0;
    this.#draft.set(null);
    this.chosen.set(null);
    this.time.set(0);
    this.who.set(who ?? (there && spritesOf(there)[0]?.id) ?? "camera");
    this.#open.set({ name, from: who });
    // It takes the place of the problems: one of them may have led here.
    this.#studio.checking.set(false);
    if (!untracked(() => this.#studio.scripting())) this.#studio.toScript();
    // It is judged by looking at it.
    openStage(this.#studio);
  }

  close(): void {
    this.stop();
    this.#open.set(null);
  }

  // Changing it

  /** Shows it changed, before it is written. */
  sketch(keyframes: Keyframes): void {
    this.stop();
    this.#draft.set(keyframes);
  }

  forget(): void {
    this.#draft.set(null);
  }

  /** Writes it into its file. */
  write(keyframes: Keyframes): void {
    const now = this.#written();
    this.stop();
    if (now !== null && this.#put(keyframes)) {
      this.#past.push(now);
      this.#future.length = 0;
    }
    this.#draft.set(null);
  }

  /** Whether it may lose a key: one that nothing moves in is none. */
  spare(index: number): boolean {
    const now = this.#keyframes();
    return index === 0 || (now !== null && moves(now) > 1);
  }

  #written(): Keyframes | null {
    const open = untracked(this.#open);
    return open && (untracked(this.#studio.snapshot).animations[open.name] ?? null);
  }

  #put(keyframes: Keyframes): boolean {
    const open = untracked(this.#open);
    if (open === null || !this.#studio.setAnimation(open.name, keyframes)) return false;
    this.#mine = untracked(this.#studio.revision);
    return true;
  }

  /** Takes the last change back, or does it `again`, if it was made here. */
  retrace(again: boolean): boolean {
    if (untracked(this.#open) === null || untracked(this.#studio.revision) !== this.#mine) return false;
    const [from, to] = again ? [this.#future, this.#past] : [this.#past, this.#future];
    const [now, other] = [this.#written(), from.pop()];
    if (now === null || other === undefined) return false;
    this.stop();
    if (this.#put(other)) to.push(now);
    return true;
  }

  // Looking at it

  /** Shows the moment `ms`. */
  seek(ms: number): void {
    this.stop();
    const length = untracked(this.#keyframes)?.duration_ms ?? 0;
    this.time.set(Math.min(Math.max(Math.round(ms), 0), length));
  }

  stop(): void {
    this.#playing.set(false);
  }

  play(): void {
    const length = untracked(this.#keyframes)?.duration_ms;
    if (length === undefined) return;
    if (untracked(this.#playing)) return this.stop();
    const from = untracked(this.time) >= length ? 0 : untracked(this.time);
    const start = performance.now() - from;
    this.#playing.set(true);
    const step = () => {
      const now = untracked(this.#keyframes);
      if (!untracked(this.#playing) || now === null) return;
      const age = performance.now() - start;
      this.time.set(Math.round(now.loop ? age % now.duration_ms : Math.min(age, now.duration_ms)));
      if (!now.loop && age >= now.duration_ms + END_MS) return this.stop();
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  /** What of the stage is another with it. */
  changes(now: StageSnapshot): Partial<StageSnapshot> | null {
    const [open, keyframes, who] = [this.#open(), this.#keyframes(), this.who()];
    if (open === null || keyframes === null) return null;
    return posed(now, who, this.time(), keyframes, open.from === who && !keyframes.loop);
  }
}
