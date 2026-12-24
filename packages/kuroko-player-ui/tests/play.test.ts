// What moves by itself on a stage of views. The numbers of the first test are those of
// `crates/kuroko-stage-gpu/src/play.rs`: both renderers show the same frame, blink and syllable at the same moment.

import { expect, test } from "nsh/test";

import type { CharacterSnapshot } from "../src/index";
import { blinkAt, chance, frameAt, mouthAt, poseAt, Repeated, REST, seedOf, talkingAt } from "../src/stage/play";

test("the numbers are those of the graphics card", () => {
  expect(seedOf("rin")).toBe(1259513262);
  expect([0, 1, 2].map((salt) => Math.round(chance(seedOf("rin"), salt) * 1e6))).toEqual([58885, 483074, 438963]);
  const blinks = [0, 4, 8].map((alive) => Math.round(blinkAt(seedOf("rin"), 2, alive)[1]! * 1e4));
  expect(blinks).toEqual([5649, 56291, 95210]);
  expect(Array.from({ length: 10 }, (_, i) => talkingAt(seedOf("rin"), 3, i * 0.11 + 0.01)[0])).toEqual([null, 0, 0, null, 0, null, null, 1, 2, 2]);
});

const sway = {
  name: "sway",
  keyframes: {
    duration_ms: 2000,
    loop: true,
    x: [{ at: 0, value: 0, ease: "linear" }, { at: 1000, value: 0.1, ease: "linear" }, { at: 2000, value: 0, ease: "linear" }],
    tint: [{ at: 0, value: "#ffffff", ease: "linear" }, { at: 2000, value: "#000000", ease: "linear" }],
  },
};

test("a loop repeats and comes to rest", () => {
  expect(poseAt(sway.keyframes, 500)).toMatchObject({ x: 0.05, scale: 1, opacity: null });
  expect(poseAt(sway.keyframes, 1000).tint).toEqual([0.5, 0.5, 0.5]);
  const repeated = new Repeated();
  repeated.change(sway, 10, false);
  expect(repeated.at(11).x).toBe(repeated.at(13).x);
  // The same one goes on.
  repeated.change({ ...sway }, 13, true);
  expect(repeated.at(13).x).toBe(0.1);
  repeated.change(undefined, 13, false);
  const leaving = repeated.at(13.2).x;
  expect(leaving > 0.02 && leaving < 0.08).toBe(true);
  expect(repeated.at(14)).toEqual(REST);
  expect(repeated.moving(14)).toBe(false);
});

test("pictures follow one another, and the last one may stay", () => {
  const person = (once: boolean) => ({ frames: { files: ["a", "b", "c"], rate: 10, once } }) as CharacterSnapshot;
  expect([1, 1.05, 1.15, 1.35].map((alive) => frameAt(person(false), 1, alive)[0])).toEqual([0, 0, 1, 0]);
  expect([1.15, 1.25, 9].map((alive) => frameAt(person(true), 1, alive)[0])).toEqual([1, 2, 2]);
  expect(frameAt(person(true), 1, 9)[1]).toBe(null);
});

test("a mouth opens as far as the voice is loud", () => {
  expect([0, 0.2, 0.6, 1].map((level) => mouthAt(2, level))).toEqual([null, 0, 1, 1]);
  expect(mouthAt(0, 1)).toBe(null);
});
