import { type AnimatedValue, createAnimatedValue, reduceMotion, type TransformStep, untracked } from "nsh";

import type { StageCue, StageSnapshot } from "../runtime/protocol";
import type { How } from "./Effects";
import { type CameraPlace, cameraOf, nearEnough, type Size } from "./lens";
import { curve, Played, type Pose, Repeated, REST, Tween } from "./play";
import type { Moment } from "./pulse";

export const CAMERA_MS = 600;
/** How far the strongest shake moves the stage, against its height. */
const SHAKE = 0.035;
/** One swing of a shake. */
const SWING_MS = 45;

/** The picture's place in a decaying shake: alternating, never twice the same. */
function shakes(intensity: number, duration: number, phase: number): number[] {
  const swings = Math.max(4, Math.round(duration / SWING_MS));
  return Array.from({ length: swings + 1 }, (_, i) => {
    const left = 1 - i / swings;
    return i === 0 || i === swings ? 0 : Math.sin(i * 2.4 + phase) * intensity * SHAKE * left * left;
  });
}

/** A native value that is told only what is new. */
export class Dial {
  readonly value: AnimatedValue;
  constructor(private last: number) {
    this.value = createAnimatedValue(last);
  }

  set(to: number): void {
    if (to === this.last) return;
    this.last = to;
    this.value.set(to);
  }
}

/** Where the camera is and how it gets there. */
export class CameraState {
  readonly #zoom = new Tween(1);
  readonly #x = new Tween(0);
  readonly #y = new Tween(0);
  readonly #roll = new Tween(0);
  readonly #dials = { zoom: new Dial(1), x: new Dial(0), y: new Dial(0), turn: new Dial(0) };
  readonly #shake = { x: createAnimatedValue(0), y: createAnimatedValue(0) };
  readonly #repeated = new Repeated();
  #played: Played | null = null;
  #placed = false;

  /** `sizes` are those of the view the backdrop fills, and of the stage in it. */
  constructor(private sizes: () => { view: Size; stage: Size }) {}

  apply(snapshot: StageSnapshot, cues: readonly StageCue[], { now, alive }: Moment, how: How): void {
    this.#repeated.change(snapshot.camera_animation, alive, how === "instant");
    let length = CAMERA_MS;
    let animated = false;
    if (how !== "moving") this.#played = null;
    for (const cue of cues) {
      if (cue.cue === "camera") length = cue.duration_ms;
      if (how !== "moving") continue;
      if (cue.cue === "animate" && cue.on === "camera") {
        this.#played = new Played(cue.keyframes, now);
        animated = true;
      }
      if (cue.cue === "shake") {
        const { intensity, duration_ms: duration } = cue;
        void this.#shake.x.keyframes(shakes(intensity, duration, 0), { duration, easing: "linear" });
        void this.#shake.y.keyframes(shakes(intensity * 0.6, duration, 1.9), { duration, easing: "linear" });
      }
    }
    // There is no camera yet that could move, or it is at its animation's end already.
    const still = how !== "moving" || animated || !this.#placed;
    this.#placed = true;
    const { zoom, x, y, roll } = cameraOf(snapshot.camera);
    for (const [value, to] of [[this.#zoom, zoom], [this.#x, x], [this.#y, y], [this.#roll, roll]] as const) {
      if (still || value.to !== to) value.go(to, now, still ? 0 : length / 1000, curve("ease_in_out"));
    }
  }

  /** Where it is at a moment; the shake is not in it. */
  at({ now, alive }: Moment): CameraPlace {
    const pose: Pose = reduceMotion() ? REST : this.#repeated.at(alive);
    const played = this.#played?.at(now) ?? REST;
    const place = {
      zoom: this.#zoom.at(now) * played.scale * pose.scale,
      x: this.#x.at(now) + played.x + pose.x,
      y: this.#y.at(now) + played.y + pose.y,
      roll: this.#roll.at(now) + played.rotate + pose.rotate,
    };
    const { view, stage } = untracked(this.sizes);
    return { ...place, zoom: nearEnough(place, view, stage) };
  }

  step(at: Moment): true | number | null {
    const { zoom, x, y, roll } = this.at(at);
    this.#dials.turn.set(-roll);
    this.#dials.zoom.set(zoom);
    this.#dials.x.set(x);
    this.#dials.y.set(y);
    if (this.#played?.moving(at.now) === false) this.#played = null;
    if (this.#played !== null || [this.#zoom, this.#x, this.#y, this.#roll].some((value) => value.moving(at.now))) return true;
    return !reduceMotion() && this.#repeated.moving(at.alive) ? at.alive : null;
  }

  /** What it does to a stage of this size, in points. */
  transform(width: number, height: number): TransformStep[] {
    const { zoom, x, y, turn } = this.#dials;
    return [
      { translateX: this.#shake.x.mul(height) },
      { translateY: this.#shake.y.mul(height) },
      { rotate: turn.value },
      { translateX: x.value.mul(zoom.value).mul(-width) },
      { translateY: y.value.mul(zoom.value).mul(-height) },
      { scale: zoom.value },
    ];
  }
}
