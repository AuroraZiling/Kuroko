import { type App, expect, test } from "nsh/test";

import { begin, click, next, play } from "./play";

const GLOSSARY = {
  "glossary/mill.md": "# The old mill\n\nIt turns {i}slowly{/i} above {term:pond|the pond}.\n\nNobody lives there.\n",
  "glossary/pond.md": "# The pond\n\nDeep and still.\n",
  "glossary/owl.md": "# The owl\n\nNot met yet.\n",
};

const WORDS = `
**Rin**: Meet me at the {term:mill|mill}, not at the {term:pond|water}.

**Rin**: Do not be late.
`;

const TIMED = `
**Rin**: Quick! Which way?

@choice timeout=8s default=2
- Left -> @jump #left
- Right -> @jump #right

## left
You went left.

@ending left "Left"

## right
You went right.

@ending right "Right"
`;

const LOOK = "id:player >> ";

test("words can be bold, slanted and in a font of the game", async () => {
  const theme = { typography: { fonts: { hand: "mono" }, reader_fonts: ["serif"] } };
  const app = await begin("**Rin**: A {b}loud{/b} and {i}soft {b}both{/b}{/i} {font=hand}note{/font} here.", { params: { theme } });
  await app.waitFor("label:A loud and soft both note here.");
  await app.clock!.runFor(3000);
  const style = (word: string) => app.spanStyle(`${LOOK}text:${word}`);
  expect(style("loud").fontWeight).toBe(700);
  expect([style("soft").fontWeight, style("soft").italic]).toEqual([400, true]);
  expect([style("both").fontWeight, style("both").italic]).toEqual([700, true]);
  expect(style("note").fontFamily).toContain("monospace");
  // Who chose a font to read in reads all of it in that.
  await app.press("label:Config");
  await app.press("label:Font");
  await app.press("Serif");
  await app.press("label:Back to the story");
  await app.waitUntil(() => !app.shows("role:dialog"));
  expect(style("note").fontFamily).not.toContain("monospace");
  expect(style("loud").fontWeight).toBe(700);
});

test("a word of the glossary explains itself, and the story waits", async () => {
  const app = await begin(WORDS, { params: { more: GLOSSARY } });
  await app.waitFor("label:Meet me at the mill, not at the water.");
  await app.clock!.runFor(3000);
  await app.press(`${LOOK}text:mill`);
  await app.waitFor("The old mill");
  await app.waitFor("label:It turns slowly above the pond.");
  await app.waitFor("1 of 2");
  // A word in an entry leads on, and back.
  await app.press("id:entry >> text:the pond");
  await app.waitFor("label:Deep and still.");
  await app.press("label:Back to the last entry");
  await app.waitFor("label:Nobody lives there.");
  await app.press("label:Next entry");
  await app.waitFor("label:Deep and still.");
  await app.keyboard.press("space");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:entry"));
  expect(app.shows("label:Meet me at the mill, not at the water.")).toBe(true);
  // Beside the words a press reads on.
  await click(app);
  await app.waitFor("label:Do not be late.");
});

test("a word that is not written yet is no word to press", async () => {
  const app = await begin(WORDS, { params: { more: GLOSSARY } });
  await app.waitFor("label:Meet me at the mill, not at the water.");
  await app.press(`${LOOK}text:/^water/`);
  await app.clock!.runFor(100);
  expect(app.shows("id:entry")).toBe(false);
  // The press showed the line whole.
  await app.press(`${LOOK}text:/^water/`);
  await app.waitFor("id:entry");
});

test("the words of a line are in reach of the keyboard, and the met ones have a page", async () => {
  const app = await begin(WORDS, { params: { more: GLOSSARY } });
  await app.waitFor("label:Meet me at the mill, not at the water.");
  await app.clock!.runFor(3000);
  await app.keyboard.press("g");
  await app.waitFor("The old mill");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:entry"));
  await click(app);
  await app.waitFor("label:Do not be late.");
  // Here is nothing to explain.
  await app.press("label:Terms");
  await app.waitFor("2 of 3");
  expect(app.shows("The owl")).toBe(false);
  await app.press("label:The old mill");
  await app.waitFor("id:entry");
  await app.press("label:Close the entry");
  await app.waitUntil(() => !app.shows("id:entry"));
  expect(app.shows("2 of 3")).toBe(true);
  // The profile keeps them.
  const again = await play(WORDS, { params: { more: GLOSSARY }, storage: app.storage() });
  await again.press("Settings");
  await again.press("Glossary");
  await again.waitFor("2 of 3");
});

test("a game without a glossary shows nothing of one", async () => {
  const app = await begin("The first line.");
  await app.waitFor("label:The first line.");
  expect(app.shows("label:Terms")).toBe(false);
  await app.press("label:Config");
  await app.waitFor("Text speed");
  expect(app.shows("Glossary")).toBe(false);
  expect(app.shows("label:Explain the words of a line")).toBe(false);
  expect(app.shows("Time for choices")).toBe(false);
});

/** The seconds the clock shows. */
const left = (app: App) => Number.parseInt(app.texts("role:timer")[0] ?? "", 10);

/** At the menu, with its options in place. */
async function menu(more: Parameters<typeof begin>[1] = {}): Promise<App> {
  const app = await begin(TIMED, more);
  await app.waitFor("label:Quick! Which way?");
  await next(app);
  await app.waitFor("label:Left");
  return app;
}

test("a menu takes its default when the time is over", async () => {
  const app = await menu();
  expect(app.shows("label:8 s left to choose")).toBe(true);
  await app.clock!.runFor(3000);
  const before = left(app);
  expect(before).toBeLessThan(6);
  expect(before).toBeGreaterThan(3);
  // The clock waits under a page of the menu.
  await app.press("label:Config");
  await app.waitFor("Text speed");
  await app.clock!.runFor(20_000);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("role:dialog"));
  expect(left(app)).toBeGreaterThan(before - 2);
  await app.clock!.runFor(5500);
  await app.waitFor("label:You went right.");
  // Going back gives the time anew.
  await app.keyboard.press("shift+pageup");
  await app.waitFor("label:8 s left to choose");
  await app.press("label:Left");
  await app.clock!.runFor(400);
  await app.waitFor("label:You went left.");
  expect(app.shows("label:/left to choose$/")).toBe(false);
});

test("an option chosen at the last moment counts", async () => {
  const app = await menu();
  while (left(app) > 1) await app.clock!.runFor(50);
  await app.clock!.runFor(800);
  await app.press("label:Left");
  await app.clock!.runFor(1000);
  await app.waitFor("label:You went left.");
});

test("a player can have more time, or no limit", async () => {
  const app = await menu();
  await app.clock!.runFor(4000);
  await app.press("label:Config");
  await app.press("label:Time for choices");
  await app.press("Twice");
  await app.press("label:Back to the story");
  await app.waitUntil(() => !app.shows("role:dialog"));
  // About half of it was left.
  await app.clock!.runFor(100);
  expect(left(app)).toBeGreaterThan(5);
  expect(left(app)).toBeLessThan(9);
  await app.press("label:Config");
  await app.press("label:Time for choices");
  await app.press("No limit");
  await app.press("label:Back to the story");
  await app.waitUntil(() => !app.shows("role:dialog"));
  await app.clock!.runFor(60_000);
  expect(app.shows("label:/left to choose$/")).toBe(false);
  await app.press("label:Left");
  await app.clock!.runFor(400);
  await app.waitFor("label:You went left.");

  const again = await begin(TIMED, { storage: app.storage() });
  await again.waitFor("label:Quick! Which way?");
  await next(again);
  await again.waitFor("label:Left");
  expect(again.shows("label:/left to choose$/")).toBe(false);
});

const RIN = 'id: rin\nname: Rin\ntheme_color: "#f472b6"\nexpressions:\n  normal: assets/chars/rin.png\n  shy:\n    placeholder: "Turned away"\n';

test("the face of who speaks stands beside the words", async () => {
  const scene = `**Rin** (shy): Look at me.

@choice
- Yes -> @jump #end
- No -> @jump #end

## end
Nobody is here.
`;
  for (const side of ["left", "right"] as const) {
    const more = { "characters/rin.yaml": `${RIN}face: { x: 0.5, y: 0.2, size: 0.25 }\n` };
    const app = await begin(scene, { params: { more, theme: { dialogue: { face: { side, size_px: 140 } } } } });
    await app.waitFor("label:Look at me.");
    // The usual placeholder: this expression has no picture.
    const face = app.layout(`${LOOK}text:shy`)!;
    const words = app.layout("label:Look at me.")!;
    if (side === "left") expect(words.x).toBeGreaterThan(face.x + face.width);
    else expect(words.x + words.width).toBeLessThan(face.x);
    await next(app);
    await app.waitFor("label:Yes");
    expect(app.layout("label:Look at me.")!.x).toBe(words.x);
    await app.press("label:Yes");
    await app.clock!.runFor(400);
    await app.waitFor("label:Nobody is here.");
    expect(app.shows(`${LOOK}text:shy`)).toBe(false);
    if (side === "left") expect(app.layout("label:Nobody is here.")!.x).toBeLessThan(words.x);
  }
});

test("a game's own parts get the face, the clock and the glossary", async () => {
  const more = { "characters/rin.yaml": `${RIN}face: assets/chars/face_{expression}.png\n`, ...GLOSSARY };
  const app = await play(`**Rin** (shy): To the {term:mill|mill}.\n${TIMED}`, { params: { more, parts: true } });
  await app.press("label:own start");
  await app.waitFor("label:To the mill.");
  expect(app.layout("id:own-face")!.height).toBe(90);
  expect(app.shows("text:shy")).toBe(true);
  await app.clock!.runFor(3000);
  await app.press("id:own-box >> text:mill");
  await app.waitFor("id:entry");
  await app.press("label:Close the entry");
  await app.press("label:own backlog");
  await app.waitFor("1 of 3 words");
  await app.press("label:own entry The old mill");
  await app.waitFor("id:entry");
  await app.keyboard.press("escape");
  await app.press("label:own close");
  await app.waitUntil(() => !app.shows("text:/^own menu/"));
  await click(app);
  await app.waitFor("label:Quick! Which way?");
  await next(app);
  await app.waitFor("own clock 8");
  await app.waitFor("Right, at the end");
  await app.clock!.runFor(9000);
  await app.waitFor("label:You went right.");
});
