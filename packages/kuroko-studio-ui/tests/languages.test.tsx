import { mkdir, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { openBible, type Opened, openStudio, picture, said } from "./game";

let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await openBible(studio.app, "Languages");
  await studio.app.waitFor("label:Add a language");
});
afterEach(() => studio.end());

/** Adds Japanese, and gives every line its id. */
async function addJapanese(): Promise<void> {
  const { app } = studio;
  await app.press("label:Add a language");
  await app.type("label:Language", "ja");
  await app.press("日本語 (ja)");
  await app.press("Add");
  await app.press("Give them ids");
  await app.waitUntil(() => !app.shows("Give them ids"));
}

test("the game is translated beside the stage", async () => {
  const { app } = studio;
  await picture(app, "numbers");
  await addJapanese();
  expect(await studio.read("kuroko.json")).toContain('"supported": ["en", "ja"]');

  await app.press("text:/You came/");
  await app.waitFor("label:In 日本語");
  await app.type("label:In 日本語", "来たんだ。");
  await app.keyboard.press("mod+enter");
  const file = () => studio.read("locales/ja.json");
  expect(await file()).toContain("来たんだ。");
  await app.press("text:来たんだ。");
  await app.wait(200);
  await picture(app, "translation");
  // The stage says it in the language that is open, and goes back to the script's.
  await app.waitUntil(() => said(app).includes("来たんだ。"));
  await app.press("Write");
  await app.wait(200);
  expect(said(app).includes("来たんだ。")).toBe(false);

  // The line is another one now: its translation is marked until somebody looked.
  const [scene] = ["scenes/ch01_post_office.scene.md"];
  const text = await studio.read(scene!);
  await studio.write(scene!, text.replace("You came", "You are here"));
  await openBible(app, "Languages");
  await app.waitFor("Changed 1");
  await app.press("Changed 1");
  await app.press("text:来たんだ。");
  await app.press("It is still right");
  await app.waitFor("Changed");
  expect((await file()).includes('"was"')).toBe(false);
});

test("recordings are taken in by their names", async () => {
  const { app, folder } = studio;
  await app.press("English");
  await app.press("Give them ids");
  await app.waitFor("Take recordings in…");
  await picture(app, "voices");
  const id = /@id (\S+) -->\s*\n\*\*Rin/.exec(await studio.read("scenes/ch01_post_office.scene.md"))?.[1];
  const takes = `${folder}/../takes`;
  await mkdir(takes, { recursive: true });
  await writeFile(`${takes}/${id}_take2.ogg`, "a voice");
  await writeFile(`${takes}/somebody.ogg`, "a voice");
  await app.dropFiles("label:Lines to record in English", [`file:///${takes}`]);
  await app.waitFor("One recording is in the game");
  await app.waitFor("text:/No line is called somebody.ogg/");
  expect(await studio.read("kuroko.json")).toContain('"auto_voice": true');
});
