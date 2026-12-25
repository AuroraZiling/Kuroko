import { mkdir, writeFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { openBible, type Opened, openStudio, picture, said, twice, until } from "./game";

let studio: Opened;
afterEach(() => studio.end());

test("the keys lead to every part of the game", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  const parts = [["2", "2 endings"], ["3", "label:New character"], ["4", "label:Noir"], ["1", "label:Scene"]];
  for (const [key, shows] of parts) {
    await app.keyboard.press(`mod+${key}`);
    await app.waitFor(shows!);
  }
  // The drawer comes and goes; the keys work from within the script as well.
  await app.press("text:/^Forty years/");
  await app.keyboard.press("mod+b");
  await app.waitFor("label:Show the drawer");
  expect(app.shows("New scene")).toBe(false);
  await app.keyboard.press("mod+b");
  await app.waitFor("New scene");
  await app.keyboard.press("mod+shift+m");
  await app.waitFor("label:What to look at");
  await app.keyboard.press("mod+shift+m");
  await app.waitUntil(() => !app.shows("label:What to look at"));
});

test("the stage is lit from the start, and says where it is", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.waitUntil(() => said(app).includes("The post office on Lantern Hill"));
  await app.waitFor("label:Beat 1 of 15 in this part");
  await app.press("label:On to the next line");
  // The second one is only for who was here before.
  await app.waitFor("text:ch01_post_office · #start · Beat 3");
  await app.press("Story Map");
  // The place leads back to its line.
  await app.press("text:ch01_post_office · #start · Beat 3");
  await app.waitFor("label:Scene");
  // Alone it fills the window, and Escape brings the rest back.
  await app.press("label:Full screen");
  await app.waitUntil(() => !app.shows("label:Scene"));
  await app.keyboard.press("Escape");
  await app.waitFor("label:Scene");
});

test("music above the first part hides no line from the stage", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, read, write } = studio;
  const file = "scenes/ch01_post_office.scene.md";
  await write(file, (await read(file)).replace("## start | Closing Time", "@bgm parting\n\n## start | Closing Time"));
  await app.waitFor("text:parting");
  await app.press("text:/^Forty years/");
  await app.waitUntil(() => said(app).includes("Forty years"));
  await app.waitFor("text:/#start · Beat \\d+$/");
});

test("a part on the story map opens in the script", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("Story Map");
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
  await app.waitFor("Dark");
  await app.press("Dark");
  await app.wait(200);
  await picture(app, "script-dark");
  await openBible(app, "Cast");
  await app.wait(300);
  await picture(app, "world-dark");
  await app.press("Story Map");
  await app.wait(200);
  await picture(app, "board-dark");
  await app.press("Look");
  await app.wait(400);
  await picture(app, "look-dark");
  await app.press("label:Ways to play");
  await app.wait(200);
  await picture(app, "play-menu-dark");
  await app.keyboard.press("Escape");
  await app.press("The Last Lamp on Lantern Hill");
  await app.waitFor("Close the game");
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
  await app.waitFor("label:Not saved yet");
  await picture(app, "unsaved");
  expect(await read(file)).toBe(text);
  await app.keyboard.press("mod+s");
  await until(app, async () => (await read(file)) === mine);
  await app.waitUntil(() => !app.shows("label:Not saved yet"));
});

test("a file that is no text is a problem of its own", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, folder, write } = studio;
  // Two characters as GBK has them, which many editors in China save.
  await writeFile(`${folder}/scenes/ch03.scene.md`, new Uint8Array([0x23, 0x23, 0x20, 0x61, 0x0a, 0xcf, 0xc8, 0xdd, 0x85, 0x0a]));
  const problem = "label:/^Error: the file is not UTF-8 text, scenes.ch03.scene.md line 2/";
  await app.waitFor("label:1 problem");
  await app.press("label:1 problem");
  await app.waitFor(problem);
  await app.press(problem);
  await app.waitFor("scenes/ch03.scene.md cannot be shown");
  await picture(app, "no-text");
  await write("scenes/ch03.scene.md", "## a\n@ending done\n");
  await app.waitUntil(() => !app.shows(problem));
});
