import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, windowed } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const FIRST = "The post office on Lantern Hill closes today. Not for the night. For good.";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Stage and script");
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

test("words written in the visual editor are in the source, and nothing else changes", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("End");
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
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/sou");
  await app.waitFor("label:What to write");
  await picture(app, "menu");
  await app.keyboard.press("Enter");
  await app.waitUntil(() => !app.shows("label:What to write"));
  await app.wait(300);
  await picture(app, "card-form");
  expect(await saved()).toContain("For good.\n\n@se ");
});

test("the form that opens is of the block at the caret", async () => {
  const { app } = studio;
  const forms = () => app.count("label:Shows") + app.count("label:Shown as");
  await app.press("text:/^You came/");
  await app.wait(200);
  const details = forms();
  await app.press("text:post office");
  await app.wait(400);
  // Its form, and its details in place of the line's.
  expect(app.count("label:Shows")).toBe(2);
  expect(app.count("label:Shown as")).toBe(0);
  await app.keyboard.press("mod+enter");
  await app.wait(400);
  expect(app.count("label:Shows")).toBe(2);
  await app.keyboard.press("escape");
  await app.wait(400);
  expect(forms()).toBe(details);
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

test("a character is called with @", async () => {
  const { app } = studio;
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("End");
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
  await app.waitFor("label:1 problem");
  await app.press("label:1 problem");
  await app.waitUntil(() => app.texts().some((line) => line.includes("nowhere")));
  await picture(app, "problems");
  await app.press("text:KRK-E003");
});

test("a scene is made and opened", async () => {
  const { app } = studio;
  await app.press("label:New scene");
  await app.type("label:Title", "The last train");
  await app.press("Create");
  await app.waitUntil(() => app.texts().includes("3 scenes"));
  expect(await studio.read("scenes/the_last_train.scene.md")).toContain('title: "The last train"');
});

test("an edit from another program shows in both editors", async () => {
  const { app } = studio;
  await app.press("text:The register needs a name for today's helper. Write it properly; it's the last page.");
  await app.keyboard.press("End");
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
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("End");
  await app.type("label:Scene", " Mine.");
  await studio.write(FILE, (await studio.read(FILE)).replace("closes today", "closes tomorrow"));
  await app.waitFor("Keep mine");
  await picture(app, "conflict");
  await app.press("Keep mine");
  await app.waitUntil(() => !app.shows("Keep mine"));
  expect(await saved()).toContain(`${FIRST} Mine.`);
});
