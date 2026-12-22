import { expect, test } from "nsh/test";

import { contrast, gameTheme, textOn } from "../src/theme";
import { timeline, units } from "../src/text";

test("a line is cut into what a reader sees as characters", () => {
  const list = units([{ text: "e\u0301 👩‍👩‍👧!" }, { text: "漢字", ruby: "かんじ" }]);
  // Ruby shows with its base, at once.
  expect(list.map((unit) => unit.text)).toEqual(["e\u0301", " ", "👩‍👩‍👧", "!", "漢字"]);
  // Marks count Unicode scalar values.
  expect(list.map((unit) => unit.at)).toEqual([0, 2, 3, 8, 9]);
});

test("marks stand between the characters around them", () => {
  const beats = timeline(units([{ text: "ab" }]), [
    { at: 1, kind: "cue" },
    { at: 2, kind: "pause", ms: null },
  ]);
  expect(beats.map((beat) => beat.do)).toEqual(["show", "cue", "show", "pause"]);
});

test("text on a color can be read", () => {
  for (const color of ["#f472b6", "#38bdf8", "#fde047", "#1e3a8a", "#000000", "#ffffff"]) {
    expect(contrast(color, textOn(color))).toBeGreaterThan(4.5);
  }
});

test("every token of theme.json is given at run time", async () => {
  const declared = await import("../theme.json");
  const info = {
    preset: "noir-suspense", accent: "#dc2626", dialogue_bg: "rgba(8, 8, 10, 0.92)", dialogue_text: "#e7e5e4", nameplate_bg: "#292524",
    radius_px: 2, backdrop_blur_px: 0, font_family: "serif", dialogue_font_size: 22, line_height: 1.6,
  };
  const given = gameTheme(info) as { cssVars: { theme: object; light: object } };
  const names = (vars: { theme: object; light: object }) => [...Object.keys(vars.theme), ...Object.keys(vars.light)].sort();
  expect(names(given.cssVars)).toEqual(names((declared.default as unknown as { cssVars: { theme: object; light: object } }).cssVars));
});
