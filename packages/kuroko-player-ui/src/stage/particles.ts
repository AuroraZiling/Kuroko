// Where what falls and floats over the stage is at a moment. Every piece follows from its number and the time, so
// nothing is kept between pictures.
//
// `crates/kuroko-stage-gpu/src/shaders/particles.wgsl` is the same for the graphics card: what changes here changes
// there. Lengths are in heights of the stage.

import type { Particles } from "../runtime/protocol";
import type { CameraPlace } from "./lens";
import { chance, type Rgb, rgb } from "./play";

/** What the pieces are seen through. */
export interface Lens extends CameraPlace {
  /** The stage's width over its height. */
  aspect: number;
  /** The view against the stage: more than 1 where the stage bleeds. */
  width: number;
  height: number;
}

export interface Piece {
  /** Its middle, from the middle of the stage. */
  x: number;
  y: number;
  /** Half of its width, before it is turned, and half of its height. */
  wide: number;
  high: number;
  /** In radians. */
  angle: number;
  color: Rgb;
  alpha: number;
  /** How far out of focus it is. */
  far: number;
  /** The place of its picture in the list. */
  picture: number;
}

const mix = (a: number, b: number, way: number) => a + (b - a) * way;
const smooth = (from: number, to: number, x: number) => {
  const way = Math.min(Math.max((x - from) / (to - from), 0), 1);
  return way * way * (3 - 2 * way);
};
const wrapped = (x: number) => x + 0.5 - Math.floor(x + 0.5) - 0.5;

/** How many numbers of its own a piece has, and those of all pieces so far. */
const OWN = 11;
const chances: number[] = [];

/** The pieces there are at `amount` from 0 to 1, `time` seconds after the first picture. */
export function piecesAt(kind: Particles, amount: number, time: number, lens: Lens): Piece[] {
  const pieces = kind.amount * Math.min(Math.max(amount, 0), 1);
  const count = Math.ceil(pieces);
  while (chances.length < count * OWN) chances.push(chance(Math.floor(chances.length / OWN), chances.length % OWN));

  const drawn = kind.pictures.length > 0;
  const streak = !drawn && kind.shape === "streak";
  const soft = !drawn && (kind.shape === "flake" || kind.shape === "mote");
  const [dx, dy] = kind.drift;
  const swayRate = (Math.PI * 2 * 1000) / Math.max(1, kind.sway_ms);
  const idle = 1 - smooth(0.01, 0.06, Math.hypot(dx, dy));
  const farthest = Math.max(Math.abs(kind.depth[0]), Math.abs(kind.depth[1]), 0.001);
  const [one, other] = [rgb(kind.colors[0]), rgb(kind.colors[1])];
  const [faint, strong] = kind.opacity;
  const spin = (kind.spin * Math.PI) / 180;

  const all: Piece[] = [];
  for (let index = 0; index < count; index++) {
    const own = (salt: number) => chances[index * OWN + salt]!;
    // More of them far away, as a room is wider there.
    const away = own(3) ** (streak ? 1 : 1.35);
    const depth = mix(kind.depth[0], kind.depth[1], away);
    const near = 1 / (1 / lens.zoom - depth);
    const phase = own(6) * 6.2832;
    const rate = swayRate * mix(0.65, 1.35, own(5));
    const way = Math.sin(time * rate + phase);
    // What hardly drifts wanders about; what falls sways.
    const about = Math.cos(time * rate * 0.8 + phase * 1.7);
    const speed = mix(kind.speed[0], kind.speed[1], own(4)) * time;
    // The field has no end: what leaves on one side comes back on the other.
    const room = (Math.max(1, 1 / lens.zoom) - depth) * 1.2;
    const [roomX, roomY] = [room * lens.aspect * lens.width, room * lens.height];
    const x = wrapped(own(1) + (way * kind.sway + dx * speed - lens.x * lens.aspect) / roomX) * roomX * near;
    const y = wrapped(own(2) + (mix(way * way * 0.34, about, idle) * kind.sway + dy * speed - lens.y) / roomY) * roomY * near;

    const far = Math.abs(depth);
    // What is out of focus is larger.
    const high = mix(kind.size[0], kind.size[1], own(7)) * 0.5 * near * (soft ? 1 + far * (kind.shape === "mote" ? 1.4 : 0.7) : 1);
    // As it turns over it is a line for a moment.
    const tilt = mix(1, Math.cos(time * mix(1.1, 2.4, own(9)) + phase), kind.tumble ? 1 : 0);
    const wide = (streak ? 0.0011 * near : high) * mix(0.22, 1, Math.abs(tilt));
    const shade = mix(0.86, 1, tilt * 0.5 + 0.5);
    const blend = own(10);
    const blink = Math.sin(time * mix(0.5, 1.4, own(9)) + phase * 2);
    const strength = mix(strong, faint, Math.min(far / farthest, 1)) * (1 - kind.glint + kind.glint * blink);
    all.push({
      x,
      y,
      wide,
      high,
      // A streak lies along its way.
      angle: streak ? Math.atan2(-dx, dy) : (own(8) * 2 - 1) * spin * time + (spin > 0 ? phase : 0),
      color: [mix(one[0], other[0], blend) * shade, mix(one[1], other[1], blend) * shade, mix(one[2], other[2], blend) * shade],
      alpha: Math.max(0, strength) * Math.min(Math.max(pieces - index, 0), 1),
      far,
      picture: drawn ? index % Math.min(kind.pictures.length, 3) : 0,
    });
  }
  return all;
}
