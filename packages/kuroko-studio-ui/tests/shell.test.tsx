import { mkdir, writeFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, twice, until } from "./game";

let studio: Opened;
afterEach(() => studio.end());

test("the keys lead through the workspaces", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.keyboard.press("mod+1");
  await app.waitFor("label:New character");
  await app.keyboard.press("mod+2");
  await app.waitFor("2 endings");
  await app.keyboard.press("mod+4");
  await app.waitFor("label:Noir");
  await app.keyboard.press("mod+3");
  await app.waitFor("label:Scene");
});

test("a part on the storyboard opens in the script", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("Storyboard");
  await twice(app, "label:/^Until It Goes Out/");
  await app.waitFor("label:Scene");
  await app.waitUntil(() => app.texts().includes("Until It Goes Out"));
});

test("anything is found by its words", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.keyboard.press("mod+k");
  await app.type("role:dialog >> label:Find anything", "best handwriting");
  await app.waitUntil(() => app.texts().some((line) => line.includes("Forty years")));
  await app.wait(300);
  await picture(app, "finder");
  await app.keyboard.press("Enter");
  // The caret is in the line: its details show.
  await app.waitFor("label:Shown as");
  // A closed game lets its folder go: the index of its words was open.
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("New game");
});

test("the menu of the game sets the look and closes the game", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Dark");
  await app.wait(200);
  await picture(app, "script-dark");
  await app.press("Bible and cast");
  await app.wait(300);
  await picture(app, "world-dark");
  await app.press("Storyboard");
  await app.wait(200);
  await picture(app, "board-dark");
  await app.press("Theme and export");
  await app.wait(400);
  await picture(app, "look-dark");
  await app.press("label:Ways to play");
  await app.wait(200);
  await picture(app, "play-menu-dark");
  await app.keyboard.press("Escape");
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("New game");
  await picture(app, "welcome-dark");
  expect(JSON.parse(app.storage()["studio"]!).scheme).toBe("dark");
});

test("edits are back when Studio ended before they were saved", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, folder, read, write } = studio;
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("New game");
  // What a Studio leaves that did not get to close the game.
  const file = "scenes/ch01_post_office.scene.md";
  const text = await read(file);
  const mine = text.replace("Forty years", "Fifty years");
  expect(mine).not.toBe(text);
  await mkdir(`${folder}/.cache/unsaved/1`, { recursive: true });
  await write(".cache/unsaved/1/a.json", JSON.stringify({ file, base: text, text: mine }));
  await app.press("label:Open The Last Lamp on Lantern Hill");
  await app.waitFor("Unsaved edits are back");
  await app.waitFor("label:unsaved changes");
  await picture(app, "unsaved");
  expect(await read(file)).toBe(text);
  await app.keyboard.press("mod+s");
  await until(app, async () => (await read(file)) === mine);
  await app.waitUntil(() => !app.shows("label:unsaved changes"));
});

test("a file that is no text is a problem of its own", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, folder, write } = studio;
  await app.keyboard.press("mod+3");
  // Two characters as GBK has them, which many editors in China save.
  await writeFile(`${folder}/scenes/ch03.scene.md`, new Uint8Array([0x23, 0x23, 0x20, 0x61, 0x0a, 0xcf, 0xc8, 0xdd, 0x85, 0x0a]));
  const problem = "label:/^error: the file is not UTF-8 text, scenes.ch03.scene.md line 2/";
  await app.press("label:Problems and unresolved assets");
  await app.waitFor(problem);
  await app.press(problem);
  await app.waitFor("scenes/ch03.scene.md cannot be shown");
  await picture(app, "no-text");
  await write("scenes/ch03.scene.md", "## a\n@ending done\n");
  await app.waitUntil(() => !app.shows(problem));
});
