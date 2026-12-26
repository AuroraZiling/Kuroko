import { mkdir } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, windowed } from "./game";

// What the script speaks of is looked up beside it: the caret, the words and what is selected stay as they are.

const FILE = "scenes/ch01_post_office.scene.md";
const CARD = "id:reference";
let studio: Opened;
afterEach(() => studio.end());

/** The whole script as it is on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

/** Opens the game with a glossary and a line that uses it. */
async function start() {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await mkdir(`${studio.folder}/glossary`, { recursive: true });
  await studio.write("glossary/franking.md", "# Franking\n\nThe mark that says a letter is paid for.\n");
  const line = "**Postmaster**: No more {term:franking|franking} here, please, and no {term:pouch|pouch}.";
  await studio.write(FILE, (await studio.read(FILE)).replace(/(sit down\. We'll do the shelves\.\n)/, (found) => `${found}\n${line}\n`));
  await app.waitFor("text:/^No more/");
  await app.press("text:/^No more/");
  await app.keyboard.press("End");
}

test("a name and a word are looked up while a line is written", async () => {
  await start();
  const { app } = studio;
  const before = await saved();
  // Whoever says the line, by the name it has here.
  await app.keyboard.press("mod+shift+i");
  await app.waitFor(`${CARD} >> text:Haru`);
  expect(app.texts(CARD).some((words) => words.includes("Postmaster"))).toBe(true);
  await picture(app, "reference");
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows(CARD));
  await app.type("label:Scene", " Never.");
  expect(await saved()).toBe(before.replace("{term:pouch|pouch}.", "{term:pouch|pouch}. Never."));
  // A word that nothing is written about yet: it is made from there, by its name.
  for (let step = 0; step < 8; step += 1) await app.keyboard.press("ArrowLeft");
  await app.keyboard.press("mod+shift+i");
  await app.waitFor(`${CARD} >> text:The glossary has nothing on “pouch” yet.`);
  await app.press(`${CARD} >> role:button[New glossary entry]`);
  await app.waitFor("role:dialog");
  expect(app.texts("role:dialog").join() + app.value("role:dialog >> label:Title")).toContain("pouch");
  await app.keyboard.press("Escape");
});

test("a note stays beside the script, leads to the Bible and is there the next time", async () => {
  await start();
  const { app } = studio;
  const before = await saved();
  for (let step = 0; step < 25; step += 1) await app.keyboard.press("ArrowLeft");
  await app.keyboard.press("mod+shift+i");
  await app.waitFor(`${CARD} >> text:Franking`);
  await app.press(`${CARD} >> role:button[Keep beside the script]`);
  // A window takes the keyboard to the button: `type` finds it there, unless the line has got it back.
  await windowed(app, "the keyboard once a note is kept");
  const beside = "label:Beside the script";
  await app.waitFor(`${beside} >> text:The mark that says a letter is paid for.`);
  await picture(app, "beside");
  await app.type("label:Scene", "old ");
  expect(await saved()).toContain("No more {term:franking|franking}old  here");
  expect(before).toContain("No more {term:franking|franking} here");
  // All of it is in the Bible, and one step back is the line again.
  await app.press(`${beside} >> role:button[Open in Bible]`);
  await app.waitFor("label:Page");
  await app.keyboard.press("alt+left");
  await app.waitFor(beside);
  await app.type("label:Scene", "new ");
  expect(await saved()).toContain("{term:franking|franking}old new  here");
  await app.press("The Last Lamp on Lantern Hill >> nth=0");
  await app.press("Close the game");
  await app.press("label:/^Open ?.*Hill$/");
  await app.waitFor(`${beside} >> text:The mark that says a letter is paid for.`);
  await app.press("label:Keep Franking here no longer");
  await app.waitUntil(() => !app.shows(beside));
});
