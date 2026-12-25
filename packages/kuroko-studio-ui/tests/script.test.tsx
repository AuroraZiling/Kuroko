import { mkdir, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, windowed } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const FIRST = "The post office on Lantern Hill closes today. Not for the night. For good.";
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

/** Puts the caret at the end of a line. With the stage away it fits in one row, and that is where End goes. */
async function toEnd(line: string) {
  const { app } = studio;
  await app.keyboard.press("mod+shift+b");
  await app.waitUntil(() => !app.shows("id:stage"));
  await app.press(`text:${line}`);
  await app.keyboard.press("End");
}

test("words written in the visual editor are in the source, and nothing else changes", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await toEnd(FIRST);
  await app.type("label:Scene", " So they say.");
  expect(await saved()).toBe(before.replace(FIRST, `${FIRST} So they say.`));
  await app.press("Source");
  await app.waitFor("label:Script");
  expect(app.value("label:Script")).toContain("For good. So they say.");
  // Undone where it was written.
  await app.press("Visual");
  await app.press(`text:${FIRST} So they say.`);
  await app.keyboard.press("mod+z");
  expect(await saved()).toBe(before);
});

test("the slash menu writes a card, and its form changes it", async () => {
  const { app } = studio;
  await toEnd(FIRST);
  await app.keyboard.press("Enter");
  // An input method opens at the field of the caret, also where the page is in the middle of a wide pane.
  const beside = app.layout(`text:${FIRST}`)!.x;
  await app.waitUntil(() => Math.abs(app.layout("label:Scene")!.x - beside) < 4);
  await app.type("label:Scene", "/sou");
  await app.waitFor("label:What to write");
  await picture(app, "menu");
  await app.keyboard.press("Enter");
  await app.waitUntil(() => !app.shows("label:What to write"));
  await app.wait(300);
  await picture(app, "card-form");
  expect(await saved()).toContain("For good.\n\n@se ");
});

test("the keys of an input method are its own", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await toEnd(FIRST);
  // Enter takes the word that is being made: the line stays one.
  await app.compose("label:Scene", "ni hao");
  await app.keyboard.press("Enter");
  expect(await saved()).toBe(before.replace(FIRST, `${FIRST}ni hao`));
  // Nor does it take what the menu offers.
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/");
  await app.waitFor("label:What to write");
  await app.compose("label:Scene", "yin yue");
  await app.keyboard.press("Enter");
  await app.wait(300);
  expect(await saved()).toBe(before.replace(FIRST, `${FIRST}ni hao\n\n/yin yue`));
});

test("the form that opens is of the block at the caret", async () => {
  const { app } = studio;
  const forms = () => app.count("label:Shows") + app.count("label:Shown as");
  await app.press("text:/^You came/");
  await app.wait(200);
  expect(forms()).toBe(1);
  await app.press("text:post office");
  await app.wait(400);
  // Its form is in place of the line's.
  expect(app.count("label:Shows")).toBe(1);
  expect(app.count("label:Shown as")).toBe(0);
  // Without the stage it opens beside the card.
  await app.keyboard.press("mod+shift+b");
  await app.waitUntil(() => app.count("label:Shows") === 0);
  await app.keyboard.press("mod+enter");
  await app.waitFor("label:Shows");
  await picture(app, "form-beside");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("label:Shows") === 0);
});

test("a transition follows a mask that is chosen with it", async () => {
  const { app } = studio;
  await app.press("text:post office");
  await app.wait(400);
  await app.press("label:Transition >> nth=0");
  await app.press("Rule");
  await app.waitFor("label:The mask it follows");
  // It keeps its time, and has a mask from the start: without one it is no transition.
  expect(await saved()).toContain('half-packed crates" transition=rule("clock", 1.2s) wait');
  await picture(app, "mask");
  await app.press("label:Transition >> nth=0");
  await app.press("Dissolve");
  await app.waitUntil(() => !app.shows("label:The mask it follows"));
  expect(await saved()).toContain('half-packed crates" transition=dissolve(1.2s) wait');
});

test("clothes, props and the game's own effects are told and chosen", async () => {
  const { app, folder, read, write } = studio;
  await mkdir(`${folder}/assets/effects`, { recursive: true });
  await writeFile(`${folder}/assets/effects/heat.wgsl`, "fn shade(uv: vec2f) -> vec4f { return sample_content(uv); }\n");
  const card = "characters/rin.yaml";
  await write(card, (await read(card)).replace("expressions:", "outfits: [casual, uniform]\nexpressions:"));
  const cards = '@show rin/smile outfit={{player.mood}}\n@prop paper_lantern "A paper lantern, lit" size=0.4\n@fx rain\n@prop all clear\n\n';
  await write(FILE, (await read(FILE)).replace(FIRST, `${cards}${FIRST}`));
  await app.waitFor("Rin smile ([player.mood])");
  // Of a long row the first cards are there, and the number of the others.
  expect(app.shows("every prop leaves")).toBe(false);
  await app.press("label:Show 2 more cards");
  await app.waitFor("every prop leaves");
  await app.press("text:Rin smile ([player.mood])");
  // What is seldom chosen is in a fold, which says what of it is.
  await app.press("label:More: Outfit");
  await app.waitFor("label:Outfit");
  await app.press("label:Outfit");
  await picture(app, "outfit-choice");
  await app.press("uniform");
  await app.waitFor("Rin smile (uniform)");
  await app.press("text:paper lantern");
  await app.waitFor("label:Size");
  await picture(app, "prop-form");
  await app.press("text:rain");
  await app.waitFor("label:Effect");
  await app.press("label:Effect");
  await app.press("Heat");
  await app.wait(300);
  const script = await saved();
  expect(script).toContain("@show rin/smile outfit=uniform\n");
  expect(script).toContain('@prop paper_lantern "A paper lantern, lit" size=0.4\n');
  expect(script).toContain("@fx heat\n");
});

test("a character is called with @", async () => {
  const { app } = studio;
  await toEnd(FIRST);
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "@har");
  await app.waitFor("label:What to write");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "Late again.");
  expect(await saved()).toContain("For good.\n\n**Haru**: Late again.\n");
});

test("the speaker and the expression of a line are picked", async () => {
  const { app } = studio;
  if (!(await windowed(app, "a press on a speaker"))) return;
  await app.press("label:Speaker: Rin, smile >> nth=0");
  await app.press("label:Expression >> nth=0");
  await app.press("shy");
  expect(await saved()).toContain("**Rin** (shy): The register needs a name");
});

test("a mistake in the source is a problem that leads to its line", async () => {
  const { app } = studio;
  await app.press("Source");
  await app.waitFor("label:Script");
  await studio.write(FILE, (await studio.read(FILE)).replace("@jump #sealed", "@jump #nowhere"));
  await app.waitFor("label:2 problems");
  await app.press("label:2 problems");
  await app.waitFor("text:KRK-E003");
  await picture(app, "problems");
  await app.press("text:KRK-E003");
});

test("a scene is made and opened", async () => {
  const { app } = studio;
  await app.press("label:/^Scene: The Last Day of the Post Office\\./");
  await app.press("New scene…");
  await app.type("label:Title", "The last train");
  await app.press("Create");
  await app.waitFor("label:/^Scene: The last train\\./");
  expect(await studio.read("scenes/the_last_train.scene.md")).toContain('title: "The last train"');
});

test("an edit from another program shows in both editors", async () => {
  const { app } = studio;
  await toEnd("The register needs a name for today's helper. Write it properly; it's the last page.");
  await studio.write(
    FILE,
    (await studio.read(FILE)).replace("closes today", "closes tomorrow").replace("The register needs a name", "This register needs a name"),
  );
  await app.waitUntil(() => app.texts().some((line) => line.includes("closes tomorrow. Not for the night")));
  // The caret is where it was, in a line that is another now.
  await app.type("label:Scene", " So.");
  expect(await saved()).toContain("**Rin** (smile): This register needs a name for today's helper. Write it properly; it's the last page. So.");
  await app.press("Source");
  await app.waitFor("label:Script");
  expect(app.value("label:Script")).toContain("closes tomorrow");
});

test("the source takes back what it began with", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await app.press("Source");
  await app.waitFor("label:Script");
  await app.type("label:Script", "\nMine.\n");
  expect(await saved()).toContain("Mine.");
  for (const now of [before, before.replace("closes today", "closes tomorrow"), before]) {
    await studio.write(FILE, now);
    await app.waitUntil(() => app.value("label:Script")?.trim() === now.trim());
  }
  await app.type("label:Script", "Yours.");
  expect(await saved()).toContain("Yours.");
});

test("changes on both sides ask which to keep", async () => {
  const { app } = studio;
  await toEnd(FIRST);
  await app.type("label:Scene", " Mine.");
  await studio.write(FILE, (await studio.read(FILE)).replace("closes today", "closes tomorrow"));
  await app.waitFor("Keep mine");
  await picture(app, "conflict");
  await app.press("Keep mine");
  await app.waitUntil(() => !app.shows("Keep mine"));
  expect(await saved()).toContain(`${FIRST} Mine.`);
});
