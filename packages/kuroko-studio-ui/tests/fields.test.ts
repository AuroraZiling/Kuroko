import { expect, test } from "nsh/test";

import type { Json } from "../src/native/types";
import { clashing, equal, fieldsBetween, pruned, valueAt } from "../src/fields";

test("only what was changed differs between two versions of a file", () => {
  const before = { tokens: { accent: "#fff", text: "#000" }, layout: { title: { anchor: "left", offset: [1, 2], width: 760 } } };
  const after = { tokens: { accent: "#f00", text: "#000" }, layout: { title: { anchor: "left", offset: [1, 12], width: 760 } } };
  expect(fieldsBetween(before, before)).toEqual([]);
  expect(fieldsBetween(before, after)).toEqual([
    { path: ["tokens", "accent"], from: "#fff", to: "#f00" },
    // The two halves of a place go together.
    { path: ["layout", "title", "anchor"], from: "left", to: "left" },
    { path: ["layout", "title", "offset"], from: [1, 2], to: [1, 12] },
  ]);
  expect(fieldsBetween({}, { hud: { items: [1] } })).toEqual([{ path: ["hud", "items"], from: null, to: [1] }]);
  expect(fieldsBetween({ hud: {} }, {})).toEqual([{ path: ["hud"], from: {}, to: null }]);
  expect(fieldsBetween({ a: 1, b: 2 }, { a: 1 })).toEqual([{ path: ["b"], from: 2, to: null }]);
});

test("an object goes with the last value that is taken out of it", () => {
  const now = { layout: { title: { offset: [1, 2], width: 620 }, menu: { width: 200 } } };
  const out = (...path: string[]) => ({ path, from: valueAt(now, path), to: null });
  expect(pruned(now, [out("layout", "title", "offset")])).toEqual([out("layout", "title", "offset")]);
  const title = [out("layout", "title", "offset"), out("layout", "title", "width")];
  expect(pruned(now, title)).toEqual([out("layout", "title")]);
  expect(pruned(now, [...title, out("layout", "menu", "width")])).toEqual([out("layout")]);
  // Unless something is put into it as well.
  const put = { path: ["layout", "title", "anchor"], from: null, to: "top" };
  expect(pruned(now, [...title, put])).toEqual([...title, put]);
});

test("a field clashes when somebody else gave it a value of their own", () => {
  const fields = [{ path: ["layout", "title", "width"], from: 760, to: 700 }];
  const now = (width?: number): Json => ({ layout: { title: width === undefined ? {} : { width } } });
  expect(clashing(now(760), fields)).toEqual([]);
  expect(clashing(now(700), fields)).toEqual([]);
  expect(clashing(now(620), fields)).toEqual(fields);
  expect(clashing(now(), fields)).toEqual(fields);
  expect(valueAt(now(620), ["layout", "title", "width"])).toBe(620);
  expect(valueAt(now(), ["layout", "menu", "width"])).toBe(null);
  expect(equal({ a: 1, b: [1, { c: null }] }, { b: [1, {}], a: 1 })).toBe(true);
  expect(equal({ a: 1 }, { a: 1, b: 2 })).toBe(false);
});
