// What moves by itself: animations of the game, frames, eyes and mouths. Pure functions of the time.
//
// `crates/kuroko-stage-gpu/src/{tween,play}.rs` is the same for the graphics card: what changes here changes there.

import type { AnimationSnapshot, CharacterSnapshot, Key, Keyframes } from "../runtime/protocol";

// Numbers that get somewhere in time

/** CSS `cubic-bezier` at `x`: its curve does not go back in `x`, so halving finds the place. */
function bezier(x: number, ax: number, ay: number, bx: number, by: number): number {
  if (x <= 0 || x >= 1) return Math.min(Math.max(x, 0), 1);
  const along = (t: number, a: number, b: number) => ((1 + 3 * (a - b)) * t + 3 * (b - 2 * a)) * t * t + 3 * a * t;
  let [low, high] = [0, 1];
  for (let i = 0; i < 24; i++) {
    const middle = (low + high) / 2;
    if (along(middle, ax, bx) < x) low = middle;
    else high = middle;
  }
  return along((low + high) / 2, ay, by);
}

export type Ease = (x: number) => number;

const CURVES: Readonly<Record<string, Ease>> = {
  linear: (x) => x,
  ease: (x) => bezier(x, 0.25, 0.1, 0.25, 1),
  ease_in: (x) => bezier(x, 0.42, 0, 1, 1),
  ease_out: (x) => bezier(x, 0, 0, 0.58, 1),
  ease_in_out: (x) => bezier(x, 0.42, 0, 0.58, 1),
};

/** The easing a script names. */
export const curve = (name: string): Ease => CURVES[name] ?? CURVES.ease_in_out!;

/** A number on its way. Times are in seconds, on any one clock. */
export class Tween {
  #from: number;
  #start = 0;
  #length = 0;
  #ease: Ease = CURVES.linear!;

  constructor(private target: number) {
    this.#from = target;
  }

  /** Where it ends. */
  get to(): number {
    return this.target;
  }

  /** Goes to `to` from wherever it is, within `length` seconds. */
  go(to: number, now: number, length: number, ease: Ease): void {
    this.#from = this.at(now);
    this.target = to;
    this.#start = now;
    this.#length = length;
    this.#ease = ease;
  }

  at(now: number): number {
    if (!this.moving(now)) return this.target;
    return this.#from + (this.target - this.#from) * this.#ease(Math.max(0, now - this.#start) / this.#length);
  }

  moving(now: number): boolean {
    return this.#from !== this.target && now - this.#start < this.#length;
  }
}

// Animations

export type Rgb = readonly [red: number, green: number, blue: number];
export const WHITE: Rgb = [1, 1, 1];

/** The parts of a color such as `#ffcc88`, from 0 to 1. */
export function rgb(color: string | undefined): Rgb {
  const number = Number.parseInt((color ?? "").replace("#", ""), 16);
  if (Number.isNaN(number)) return WHITE;
  return [(number >> 16) / 255, ((number >> 8) & 255) / 255, (number & 255) / 255];
}

export const css = (color: Rgb): string => `rgb(${color.map((part) => Math.round(part * 255)).join(" ")})`;

const each = (of: (i: 0 | 1 | 2) => number): Rgb => [of(0), of(1), of(2)];

/** What an animation does to a thing at one moment. */
export interface Pose {
  x: number;
  y: number;
  scale: number;
  rotate: number;
  opacity: number | null;
  tint: Rgb | null;
}

export const REST: Pose = { x: 0, y: 0, scale: 1, rotate: 0, opacity: null, tint: null };

/** The value of a track at `ms`. */
function between<T, U>(track: readonly Key<T>[] | undefined, ms: number, mix: (a: T, b: T, way: number) => U): U | null {
  if (track === undefined || track.length === 0) return null;
  const next = track.findIndex((key) => key.at > ms);
  const to = track[next];
  const from = track.at(next === -1 ? -1 : next - 1)!;
  if (to === undefined) return mix(from.value, from.value, 0);
  if (next === 0) return mix(to.value, to.value, 0);
  return mix(from.value, to.value, curve(to.ease)((ms - from.at) / (to.at - from.at)));
}

export function poseAt(keyframes: Keyframes, ms: number): Pose {
  const number = (track: readonly Key<number>[] | undefined) => between(track, ms, (a, b, way) => a + (b - a) * way);
  return {
    x: number(keyframes.x) ?? 0,
    y: number(keyframes.y) ?? 0,
    scale: number(keyframes.scale) ?? 1,
    rotate: number(keyframes.rotate) ?? 0,
    opacity: number(keyframes.opacity),
    tint: between(keyframes.tint, ms, (a, b, way) => {
      const [from, to] = [rgb(a), rgb(b)];
      return each((i) => from[i] + (to[i] - from[i]) * way);
    }),
  };
}

/** As much of it as `share` says, from 0 to 1. */
function faded(pose: Pose, share: number): Pose {
  const factor = (value: number) => 1 + (value - 1) * share;
  const { tint } = pose;
  return {
    x: pose.x * share,
    y: pose.y * share,
    scale: factor(pose.scale),
    rotate: pose.rotate * share,
    opacity: pose.opacity === null ? null : factor(pose.opacity),
    tint: tint && each((i) => factor(tint[i])),
  };
}

/** Both, of which each is a loop: factors multiply. */
function both(a: Pose, b: Pose): Pose {
  const [one, other] = [a.tint, b.tint];
  return {
    x: a.x + b.x,
    y: a.y + b.y,
    scale: a.scale * b.scale,
    rotate: a.rotate + b.rotate,
    opacity: a.opacity === null || b.opacity === null ? (a.opacity ?? b.opacity) : a.opacity * b.opacity,
    tint: one === null || other === null ? (one ?? other) : each((i) => one[i] * other[i]),
  };
}

/** An animation that plays once. Its last keys change nothing. */
export class Played {
  constructor(
    readonly keyframes: Keyframes,
    readonly start: number,
  ) {}

  at(now: number): Pose {
    return poseAt(this.keyframes, Math.max(0, now - this.start) * 1000);
  }

  moving(now: number): boolean {
    return (now - this.start) * 1000 < this.keyframes.duration_ms;
  }
}

/** How long a loop takes to come to rest once it is stopped. */
const REST_S = 0.4;

/** The animation that repeats on something, and the last one on its way out. */
export class Repeated {
  #now: { animation: AnimationSnapshot; start: number } | null = null;
  #last: { animation: AnimationSnapshot; start: number; share: Tween } | null = null;

  /** Goes on with `next`, at once or not. */
  change(next: AnimationSnapshot | undefined, alive: number, atOnce: boolean): void {
    const known = this.#now;
    if (JSON.stringify(known?.animation) !== JSON.stringify(next)) {
      // One that was edited goes on where it is.
      const edited = known !== null && next !== undefined && known.animation.name === next.name;
      this.#now = next === undefined ? null : { animation: next, start: edited ? known.start : alive };
      this.#last = null;
      if (known !== null && !edited) {
        const share = new Tween(1);
        share.go(0, alive, REST_S, curve("ease_in_out"));
        this.#last = { ...known, share };
      }
    }
    if (atOnce) this.#last = null;
  }

  at(alive: number): Pose {
    const pose = ({ animation, start }: { animation: AnimationSnapshot; start: number }) =>
      poseAt(animation.keyframes, (Math.max(0, alive - start) * 1000) % Math.max(1, animation.keyframes.duration_ms));
    const now = this.#now === null ? REST : pose(this.#now);
    const last = this.#last;
    return last?.share.moving(alive) ? both(now, faded(pose(last), last.share.at(alive))) : now;
  }

  moving(alive: number): boolean {
    return this.#now !== null || (this.#last?.share.moving(alive) ?? false);
  }
}

// Frames, eyes and mouths

/** Which of a character's pictures are to be seen. */
export interface Look {
  /** The one of its frames. */
  frame: number;
  /** How far the mouth is open: the place in the list of its pictures. */
  mouth: number | null;
  /** How far the eyes are closed. */
  blink: number | null;
}

/** Something at a moment, and when it will be another; `null` where it stays. */
export type Until<T> = readonly [now: T, until: number | null];

/** The frame at `alive`, for pictures that began at `start`. */
export function frameAt({ frames }: CharacterSnapshot, start: number, alive: number): Until<number> {
  if (frames === undefined) return [0, null];
  const count = Math.max(1, frames.files.length);
  const rate = Math.max(0.1, frames.rate);
  const passed = Math.floor(Math.max(0, alive - start) * rate + 1e-6);
  const next = start + (passed + 1) / rate;
  if (frames.once) return passed + 1 >= count ? [count - 1, null] : [passed, next];
  return count === 1 ? [0, null] : [passed % count, next];
}

/** The frame of a picture in which nothing moves. */
export const stillFrame = ({ frames }: CharacterSnapshot): number => (frames?.once ? Math.max(0, frames.files.length - 1) : 0);

/** A number from 0 to 1 that follows from two others. */
export function chance(seed: number, salt: number): number {
  let n = (Math.imul(seed, 747796405) + Math.imul(salt, 2891336453) + 1) >>> 0;
  n = Math.imul((n >>> ((n >>> 28) + 4)) ^ n, 277803737) >>> 0;
  return (((n >>> 22) ^ n) & 0xffffff) / 16777215;
}

/** A number of its own for everyone. */
export function seedOf(id: string): number {
  let hash = 2166136261;
  for (const byte of new TextEncoder().encode(id)) hash = Math.imul(hash ^ byte, 16777619) >>> 0;
  return hash;
}

/** Everyone blinks once in this many seconds. */
const ROUND = 4;
/** How long the eyes take to close or to open, and how long they are closed. */
const LIDS = 0.05;
const CLOSED = 0.09;

/** How far the eyes are closed at `alive`, among `steps` pictures: half closed first, closed last. */
export function blinkAt(seed: number, steps: number, alive: number): Until<number | null> {
  if (steps === 0) return [null, null];
  const round = Math.max(0, Math.floor(alive / ROUND));
  // Never two in a row, and never as a clock ticks.
  const first = round * ROUND + 0.4 + chance(seed, round * 2) * (ROUND - 1.2);
  // Now and then twice.
  const twice = chance(seed, round * 2 + 1) < 0.18;
  const half = (steps - 1) * LIDS;
  const length = half * 2 + CLOSED;
  for (const start of twice ? [first, first + length + 0.12] : [first]) {
    if (alive < start) return [null, start];
    const time = alive - start;
    if (time < half) {
      const step = Math.floor(time / LIDS);
      return [step, start + (step + 1) * LIDS];
    }
    if (time < half + CLOSED) return [steps - 1, start + half + CLOSED];
    if (time < length) {
      const step = Math.floor((time - half - CLOSED) / LIDS);
      return [Math.max(0, steps - 2 - step), start + half + CLOSED + (step + 1) * LIDS];
    }
  }
  return [null, (round + 1) * ROUND];
}

/** How far a mouth is open where a voice is as loud as `level`, from 0 to 1. */
export const mouthAt = (steps: number, level: number): number | null =>
  steps > 0 && level > 0.08 ? Math.min(Math.floor(level * steps), steps - 1) : null;

/** How long a mouth stays as it is while someone talks without a voice. */
const SYLLABLE = 0.11;

/** How far a mouth is open at `alive` while its line is being written. */
export function talkingAt(seed: number, steps: number, alive: number): Until<number | null> {
  if (steps === 0) return [null, null];
  const syllable = Math.max(0, Math.floor(alive / SYLLABLE));
  // Every fourth one closes it.
  return [mouthAt(steps, (chance(seed, syllable) - 0.25) / 0.75), (syllable + 1) * SYLLABLE];
}
