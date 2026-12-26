import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture } from "./game";

// The script by the keyboard alone, and its rows of cards.

const FILE = "scenes/ch01_post_office.scene.md";
const SHELVES = "Haru, sit down. We'll do the shelves.";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** The whole script as it is on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

/** Writes in a new line below one of the script. */
async function below(line: string) {
  const { app } = studio;
  await app.press(`text:${line}`);
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
}

async function keys(...presses: string[]) {
  for (const press of presses) {
    await studio.app.keyboard.press(press);
    await studio.app.wait(60);
  }
}

test("Tab gives a line to whoever is likely to say it", async () => {
  const { app } = studio;
  await below(SHELVES);
  await app.type("label:Scene", "Must we?");
  // Rin spoke last, so it is Haru's turn; then it is Rin's, then nobody's.
  await keys("tab");
  expect(await saved()).toContain(`${SHELVES}\n\n**Haru**: Must we?\n`);
  await keys("tab");
  expect(await saved()).toContain(`${SHELVES}\n\n**Rin**: Must we?\n`);
  await keys("tab");
  expect(await saved()).toContain(`${SHELVES}\n\nMust we?\n`);
  await keys("shift+tab");
  expect(await saved()).toContain(`${SHELVES}\n\n**Rin**: Must we?\n`);
  // The caret stayed in the words.
  await app.type("label:Scene", " Now?");
  expect(await saved()).toContain("**Rin**: Must we? Now?\n");
});

test("a parenthesis at the start of a line offers the faces", async () => {
  const { app } = studio;
  await below(SHELVES);
  await keys("tab");
  await app.type("label:Scene", "(la");
  await app.waitFor("label:What to write");
  await picture(app, "faces");
  await keys("Enter");
  await app.type("label:Scene", "Must we?");
  expect(await saved()).toContain(`${SHELVES}\n\n**Haru** (laugh): Must we?\n`);
});

test("what the game has is written by its name, and writing goes on below it", async () => {
  const { app } = studio;
  await below(SHELVES);
  await app.type("label:Scene", "/rin smi");
  await app.waitFor("label:What to write");
  await picture(app, "ready");
  await keys("Enter");
  await app.type("label:Scene", "/hill");
  await app.waitFor("label:What to write");
  await keys("Enter");
  await app.type("label:Scene", "Nobody moves.");
  expect(await saved()).toContain(`${SHELVES}\n\n@show rin/smile\n@bg hill\n\nNobody moves.\n`);
});

test("cards that follow each other stand in one row", async () => {
  const { app } = studio;
  const at = (name: string) => app.layout(`label:${name}`)!;
  const [background, music, air] = [at("Background: post office, no file yet"), at("Music: evening"), at("Ambience: wind")];
  expect(music.y).toBe(background.y);
  expect(air.y).toBe(background.y);
  expect(music.x > background.x && air.x > music.x).toBe(true);
  // One more, and one less.
  await app.press("label:Music: evening");
  await keys("alt+left");
  expect(await saved()).toContain("@bgm evening fade=2s volume=0.8 loop_start=28.5714 loop_end=51.4286\n@bg post_office");
  expect(at("Music: evening").x < at("Background: post office, no file yet").x).toBe(true);
  await keys("delete");
  expect(await saved()).not.toContain("@bgm evening");
  expect(app.shows("label:Music: evening")).toBe(false);
  // What was next to it is chosen now, and words go below it.
  await app.type("label:Scene", "Dust.");
  expect(await saved()).toMatch(/@bg post_office [^\n]+ wait\n\nDust\.\n\n@bgs air wind/);
});

test("the arrows walk along a row and leave it", async () => {
  const { app } = studio;
  await app.press("label:Sound: door >> nth=0");
  await keys("right");
  await app.waitFor("label:Expression");
  await keys("left", "down");
  await app.type("label:Scene", "Oh. ");
  expect(await saved()).toContain("**Rin** (normal): Oh. You came.");
});

test("Enter goes into the form of a card, and Escape comes back", async () => {
  const { app } = studio;
  await app.press("label:Sound: door >> nth=0");
  await keys("Enter");
  await app.wait(200);
  await picture(app, "in-form");
  await app.keyboard.press("tab");
  await app.keyboard.press("escape");
  await app.wait(200);
  await app.type("label:Scene", "It rings.");
  expect(await saved()).toContain("@se door\n\nIt rings.\n\n@show rin/normal");
});

test("a card is dragged to another place among the others", async () => {
  const { app } = studio;
  const [door, rin] = [app.layout("label:Sound: door >> nth=0")!, app.layout("label:Show: Rin normal, no file yet")!];
  const by = { x: rin.x + rin.width - 6 - (door.x + door.width / 2), y: 0 };
  await app.dragAndHold("label:Sound: door >> nth=0", by);
  await app.wait(150);
  await picture(app, "card-drag");
  await app.drop();
  await app.wait(200);
  expect(await saved()).toContain("@show rin/normal enter=slide_right(0.4s)\n@se door\n\n**Rin** (normal): You came.");
});

test("Escape lets the keyboard go on to what comes after the script", async () => {
  const { app } = studio;
  await app.press(`text:${SHELVES}`);
  const before = await studio.read(FILE);
  // Neither the speaker nor the words change.
  await keys("escape", "tab", "x");
  expect(await saved()).toBe(before);
});

test("the menu shows and plays what it offers, and has at hand what was written last", async () => {
  const { app } = studio;
  await below(SHELVES);
  await app.type("label:Scene", "/hill");
  await app.waitFor("label:What to write");
  // To look at it writes nothing, and the menu is still there.
  const before = app.texts("label:What to write");
  await app.keyboard.press("alt+enter");
  await app.waitFor("label:/, large$/");
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("label:/, large$/"));
  expect(app.texts("label:What to write")).toEqual(before);
  await app.keyboard.press("Enter");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/");
  await app.waitFor("label:What to write >> text:Used lately");
  await picture(app, "menu-lately");
  expect(app.texts("label:What to write").slice(0, 2).join()).toContain("hill");
  await app.keyboard.press("Escape");
});
