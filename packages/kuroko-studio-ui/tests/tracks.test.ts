import type { Keyframes } from "kuroko-player-ui";
import { expect, test } from "nsh/test";

import { changed, keysOf, lastKey, lasting, marks, moves, said, trackOf, valueAt, withKey, without } from "../src/motion/tracks";

const NOD: Keyframes = {
  duration_ms: 600,
  y: [
    { at: 0, value: 0, ease: "ease_in_out" },
    { at: 200, value: 0.03, ease: "ease_in_out" },
    { at: 600, value: 0, ease: "ease_in_out" },
  ],
};

test("a new key is on the way between its neighbors", () => {
  const { keyframes, index } = withKey(NOD, "y", 403);
  expect(index).toEqual(2);
  expect(keysOf(keyframes, "y")[2]).toEqual({ at: 400, value: 0.015, ease: "ease_in_out" });
  // Where there is one already, it is that one.
  expect(withKey(NOD, "y", 205)).toEqual({ keyframes: NOD, index: 1 });
  // A track without any starts with what changes nothing.
  const turned = withKey(NOD, "rotate", 0);
  expect(keysOf(turned.keyframes, "rotate").map(({ at, value }) => [at, value])).toEqual([[0, 0], [10, 0]]);
  const tinted = changed(withKey(NOD, "tint", 600).keyframes, "tint", 1, { value: "#000000" });
  expect(valueAt(tinted, "tint", 300)).toEqual("#808080");
});

test("a key stays between its neighbors", () => {
  const at = (index: number, to: number) => keysOf(changed(NOD, "y", index, { at: to }), "y")[index]!.at;
  expect([at(1, 700), at(1, -5), at(1, 333), at(2, 900), at(0, 50)]).toEqual([590, 10, 330, 600, 0]);
});

test("a track without keys after its start is none", () => {
  const one = without(NOD, "y", 2);
  expect(keysOf(one, "y").length).toEqual(2);
  expect(keysOf(without(one, "y", 1), "y")).toEqual([]);
  expect([moves(NOD), moves(one)]).toEqual([2, 1]);
  expect(keysOf(without(changed(NOD, "y", 0, { value: 1 }), "y", 0), "y")[0]!.value).toEqual(0);
});

test("a movement is never shorter than its keys", () => {
  expect(lastKey(NOD)).toEqual(600);
  expect(lasting(NOD, 100).duration_ms).toEqual(600);
  expect(lasting(NOD, 1234).duration_ms).toEqual(1230);
  expect(marks(600)).toEqual([0, 100, 200, 300, 400, 500, 600]);
  expect(said(trackOf("y"), 0.035)).toEqual("3.5%");
});
