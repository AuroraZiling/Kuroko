// What a movement is made of, and how its keys are changed. A track that has keys has one at the start.

import type { Key, Keyframes } from "kuroko-player-ui";

import { w } from "../words";

export type TrackName = "x" | "y" | "scale" | "rotate" | "opacity" | "tint";

export interface Track {
  name: TrackName;
  title: string;
  /** What changes nothing. */
  rest: number | string;
  /** What one of the numbers a writer sees is in the file. */
  unit: number;
  sign: string;
  /** As the writer sees them. */
  min: number;
  max: number;
  step: number;
  /** The camera has it, too. */
  camera: boolean;
}

export const TRACKS: readonly Track[] = [
  { name: "x", title: w("Sideways"), rest: 0, unit: 0.01, sign: "%", min: -300, max: 300, step: 1, camera: true },
  { name: "y", title: w("Up and down"), rest: 0, unit: 0.01, sign: "%", min: -300, max: 300, step: 1, camera: true },
  { name: "scale", title: w("Size"), rest: 1, unit: 0.01, sign: "%", min: 1, max: 1000, step: 5, camera: true },
  { name: "rotate", title: w("Turn"), rest: 0, unit: 1, sign: "°", min: -3600, max: 3600, step: 5, camera: false },
  { name: "opacity", title: w("Opacity"), rest: 1, unit: 0.01, sign: "%", min: 0, max: 100, step: 5, camera: false },
  { name: "tint", title: w("Color"), rest: "#ffffff", unit: 1, sign: "", min: 0, max: 0, step: 1, camera: false },
];

export const trackOf = (name: TrackName): Track => TRACKS.find((track) => track.name === name)!;

export const CURVES: readonly { value: string; title: string }[] = [
  { value: "linear", title: w("Evenly") },
  { value: "ease_in", title: w("Slowly first") },
  { value: "ease_out", title: w("Slowly last") },
  { value: "ease_in_out", title: w("Softly") },
];

/** Keys stand on a grid this fine, in milliseconds, and never on one another. */
export const GRID = 10;
/** The longest movement there is to draw. */
export const LONGEST = 600_000;

type AnyKey = Key<number | string>;

export const keysOf = (keyframes: Keyframes, track: TrackName): readonly AnyKey[] => (keyframes[track] ?? []) as readonly AnyKey[];

const withKeys = (keyframes: Keyframes, track: TrackName, keys: readonly AnyKey[]): Keyframes => ({ ...keyframes, [track]: keys });

/** `value` as the file has it, for what a writer typed. */
export const fromShown = ({ unit }: Track, shown: number): number => Math.round(shown * unit * 1e4) / 1e4;
export const toShown = ({ unit }: Track, value: number): number => Math.round((value / unit) * 100) / 100;

/** A value in the writer's words. */
export const said = (track: Track, value: number | string): string =>
  typeof value === "string" ? value : `${toShown(track, value)}${track.sign}`;

const between = (value: number, low: number, high: number) => Math.min(Math.max(value, low), high);
const mix = (a: number, b: number, way: number) => a + (b - a) * way;

function mixed(a: number | string, b: number | string, way: number): number | string {
  if (typeof a === "number" && typeof b === "number") return Math.round(mix(a, b, way) * 1e4) / 1e4;
  const part = (color: number | string, i: number) => Number.parseInt(String(color).slice(1 + i * 2, 3 + i * 2), 16);
  const parts = [0, 1, 2].map((i) => Math.round(mix(part(a, i), part(b, i), way)).toString(16).padStart(2, "0"));
  return `#${parts.join("")}`;
}

/** What a new key at `at` starts as: halfway where it is halfway between two others. */
export function valueAt(keyframes: Keyframes, track: TrackName, at: number): number | string {
  const keys = keysOf(keyframes, track);
  const next = keys.findIndex((key) => key.at > at);
  if (keys.length === 0) return trackOf(track).rest;
  if (next < 0) return keys.at(-1)!.value;
  if (next === 0) return keys[0]!.value;
  const [a, b] = [keys[next - 1]!, keys[next]!];
  return mixed(a.value, b.value, (at - a.at) / (b.at - a.at));
}

/** With a key at `at`, or as near as there is room, and which one it is. */
export function withKey(keyframes: Keyframes, track: TrackName, at: number): { keyframes: Keyframes; index: number } {
  const time = between(Math.round(at / GRID) * GRID, GRID, Math.max(GRID, keyframes.duration_ms));
  const there = keysOf(keyframes, track);
  const known = there.findIndex((key) => Math.abs(key.at - time) <= GRID);
  if (known >= 0) return { keyframes, index: known };
  const start: AnyKey = { at: 0, value: trackOf(track).rest, ease: "ease_in_out" };
  const keys = there.length === 0 ? [start] : [...there];
  const made: AnyKey = { at: time, value: valueAt(keyframes, track, time), ease: "ease_in_out" };
  const index = keys.filter((key) => key.at < time).length;
  keys.splice(index, 0, made);
  return { keyframes: withKeys(keyframes, track, keys), index };
}

/** With one of its keys changed. A key stays between its neighbors, and the first one stays at the start. */
export function changed(keyframes: Keyframes, track: TrackName, index: number, change: Partial<AnyKey>): Keyframes {
  const keys = keysOf(keyframes, track);
  const key = keys[index];
  if (key === undefined) return keyframes;
  const low = index === 0 ? 0 : keys[index - 1]!.at + GRID;
  const high = index === 0 ? 0 : (keys[index + 1]?.at ?? keyframes.duration_ms + GRID) - GRID;
  const at = change.at === undefined ? key.at : between(Math.round(change.at / GRID) * GRID, low, Math.max(low, high));
  return withKeys(keyframes, track, keys.map((other, i) => (i === index ? { ...key, ...change, at } : other)));
}

/** Without one of its keys. The first one goes back to what changes nothing, and a track with no other key is none. */
export function without(keyframes: Keyframes, track: TrackName, index: number): Keyframes {
  const keys = keysOf(keyframes, track);
  if (index === 0) return changed(keyframes, track, 0, { value: trackOf(track).rest });
  const left = keys.filter((_, i) => i !== index);
  return withKeys(keyframes, track, left.length > 1 ? left : []);
}

/** The time of the last key. */
export const lastKey = (keyframes: Keyframes): number =>
  Math.max(0, ...TRACKS.map(({ name }) => keysOf(keyframes, name).at(-1)?.at ?? 0));

/** How many keys come after the start: a movement has one at least. */
export const moves = (keyframes: Keyframes): number =>
  TRACKS.reduce((count, { name }) => count + Math.max(0, keysOf(keyframes, name).length - 1), 0);

/** Takes `ms` from here on, and never less than its keys do. */
export const lasting = (keyframes: Keyframes, ms: number): Keyframes => ({
  ...keyframes,
  duration_ms: between(Math.round(ms / GRID) * GRID, Math.max(GRID, lastKey(keyframes)), LONGEST),
});

/** Where the marks of the ruler are, in milliseconds: some eight of them, at round times. */
export function marks(duration: number): number[] {
  const steps = [50, 100, 200, 500, 1000, 2000, 5000, 10_000, 30_000, 60_000];
  const step = steps.find((step) => duration / step <= 10) ?? 120_000;
  return Array.from({ length: Math.floor(duration / step) + 1 }, (_, i) => i * step);
}
