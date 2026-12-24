import { expect, test } from "nsh/test";

import { contrast, gameTheme, parseColor, surfaceOf, textOn } from "../src/theme";
import { loadFonts } from "../src/fonts";
import { timeline, units, whole } from "../src/text";
import type { ThemeInfo } from "../src/runtime/protocol";

const info = {
  preset: "noir-suspense", accent: "#dc2626", dialogue_bg: "rgba(8, 8, 10, 0.92)", dialogue_text: "#e7e5e4", nameplate_bg: "#292524",
  radius_px: 2, backdrop_blur_px: 0, font_family: "serif", title_font_family: "serif", dialogue_font_size: 22, line_height: 1.6,
  menu: {}, dialogue_position: "bottom", dialogue_width_px: 1160, dialogue_lines: 3, boxes: {},
  reader_fonts: [], fonts: {}, face_side: "left", face_size_px: 132, shadow: null, glow: null, outline: null, read_text: null, sounds: {},
  layout: {}, title_text: null, title_font_size: null, choice_bg: null, choice_text: null,
} satisfies ThemeInfo;

test("a line is cut into what a reader sees as characters", () => {
  const list = units([{ text: "e\u0301 👩‍👩‍👧!" }, { text: "漢字", ruby: "かんじ" }]);
  // Ruby shows with its base, at once.
  expect(list.map((unit) => unit.text)).toEqual(["e\u0301", " ", "👩‍👩‍👧", "!", "漢字"]);
  // Marks count Unicode scalar values.
  expect(list.map((unit) => unit.at)).toEqual([0, 2, 3, 8, 9]);
});

test("letters that hang together are written a word at a time", () => {
  const cut = (text: string) => whole(units([{ text }]).map((unit, index) => ({ unit, index })));
  expect(cut("ab 42")).toEqual([..."ab 42"].map((text, index) => ({ text, index })));
  // The mark over the letter is the letter's, the comma no part of the word.
  expect(cut("مرحبًا، يا")).toEqual([{ text: "مرحبًا", index: 0 }, { text: "،", index: 5 }, { text: " ", index: 6 }, { text: "يا", index: 7 }]);
  // The stroke and the non-joiner belong to it.
  expect(cut("العـــربية").length).toBe(1);
  expect(cut("می\u200cروم").length).toBe(1);
  // In Hebrew each letter stands alone.
  expect(cut("שלום").length).toBe(4);
});

test("marks stand between the characters around them", () => {
  const beats = timeline(units([{ text: "ab" }]), [
    { at: 1, kind: "cue" },
    { at: 2, kind: "pause", ms: null },
  ]);
  expect(beats.map((beat) => beat.do)).toEqual(["show", "cue", "show", "pause"]);
});

test("words without a box leave what is beside them a ground", () => {
  const tokens = (theme: ThemeInfo) => gameTheme(theme).cssVars!.light as { [token: string]: string };
  // An edge alone changes nothing beside the words, and neither does a clear box alone: such games look as they did.
  const outline = { color: "#000000", width: 2 };
  const clear = "rgba(8, 8, 10, 0)";
  expect(tokens({ ...info, outline })["dialogue-ground"]).toBe(info.dialogue_bg);
  expect(tokens({ ...info, dialogue_bg: clear })["dialogue-ground"]).toBe(clear);
  expect(surfaceOf({ ...info, dialogue_bg: clear }, 1).class).toBe("shadow-lg");

  const bare = { ...info, outline, dialogue_bg: clear };
  const [red, green, blue, alpha] = parseColor(tokens(bare)["dialogue-ground"]!)!;
  // On the brightest picture there is.
  const over = `rgb(${[red, green, blue].map((part) => part * alpha + 255 * (1 - alpha)).join(", ")})`;
  expect(contrast(over, bare.dialogue_text)).toBeGreaterThan(4.5);
  expect(surfaceOf(bare, 1).class).toBe("");
});

test("text on a color can be read", () => {
  for (const color of ["#f472b6", "#38bdf8", "#fde047", "#1e3a8a", "#000000", "#ffffff"]) {
    expect(contrast(color, textOn(color))).toBeGreaterThan(4.5);
  }
});

test("every token of theme.json is given at run time", async () => {
  const declared = await import("../theme.json");
  const given = gameTheme(info) as { cssVars: { theme: object; light: object } };
  const names = (vars: { theme: object; light: object }) => [...Object.keys(vars.theme), ...Object.keys(vars.light)].sort();
  expect(names(given.cssVars)).toEqual(names((declared.default as unknown as { cssVars: { theme: object; light: object } }).cssVars));
});

test("one color makes menus that can be read", () => {
  for (const background of ["#102030", "#fff7ed", "#7c3aed", "#808080"]) {
    const { cssVars } = gameTheme({ ...info, menu: { background } });
    const color = (name: string) => (cssVars!.light as { [token: string]: string })[name]!;
    expect(color("background")).toBe(background);
    for (const [ground, words] of [["background", "foreground"], ["card", "card-foreground"], ["background", "muted-foreground"]] as const) {
      expect(contrast(color(ground), color(words))).toBeGreaterThan(4.4);
    }
  }
});

test("a font of the game is known by its family once it was read", async () => {
  const font = () => (gameTheme({ ...info, font_family: "assets/fonts/a.ttf" }).cssVars!.theme as { [token: string]: string })["font-sans"];
  expect(font()).toBe("sans-serif");
  await loadFonts(["assets/fonts/a.ttf", "assets/fonts/b.ttf"], async (file) => {
    if (file.endsWith("b.ttf")) throw new Error("no font");
    return "Lora";
  });
  expect(font()).toBe("'Lora', sans-serif");
});
