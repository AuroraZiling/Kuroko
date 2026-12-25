import { mkdir, writeFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { TABLES } from "../src/words";
import { openBand, openBible, type Opened, openStudio, picture, said, twice, until } from "./game";

let studio: Opened;
afterEach(() => studio.end());

test("the keys lead to every part of the game", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  const parts = [["2", "Endings 2"], ["3", "label:New character"], ["4", "label:Noir"], ["1", "label:Scene"]];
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

test("no name of a workspace is under a button, in any language and at the smallest size", async () => {
  for (const language of ["en", "zh-CN", "ja"] as const) {
    if (language !== "en") await studio.end();
    studio = await openStudio({ reducedMotion: true, width: 1024, height: 640 }, { language });
    const { app } = studio;
    const t = (words: string) => (language === "en" ? words : TABLES[language][words]!);
    const [left, last, first] = [`text:/Lantern Hill$/ >> nth=0`, `role:tab[${t("Look")}]`, `label:${t("Hide the drawer")}`].map((part) => app.layout(part)!);
    const tabs = app.layout(`role:tab[${t("Write")}]`)!;
    expect({ language, clear: left!.x + left!.width <= tabs.x && last!.x + last!.width <= first!.x }).toEqual({ language, clear: true });
  }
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

test("a stage that fills the window makes room for where the writer goes", async () => {
  studio = await openStudio({ reducedMotion: true }, { sizes: { drawer: 260, page: 640, stage: 580 } });
  const { app } = studio;
  const sizes = () => JSON.parse(app.storage()["studio"]!).sizes;
  await app.press("text:/^Forty years/");
  await app.waitUntil(() => said(app).includes("Forty years"));
  const place = () => app.texts().find((text) => / · Beat \d+$/.test(text));
  const caret = place();
  const script = app.layout("role:tablist[Editor]");
  const parts = [["2", "Endings 2"], ["3", "label:New character"], ["4", "label:Noir"], ["1", "label:Scene"]];
  for (const [key, shows] of parts) {
    if (key !== "2") await app.keyboard.press("mod+1");
    await app.press("label:Full screen");
    await app.waitUntil(() => !app.shows("label:Workspace"));
    await app.keyboard.press(`mod+${key}`);
    await app.waitFor("label:Workspace");
    await app.waitFor(shows!);
    expect(app.shows("label:Leave the full screen")).toBe(false);
  }
  // Without the stage there is nothing to fill it with: the script is there again.
  await app.press("label:Full screen");
  await app.waitUntil(() => !app.shows("label:Workspace"));
  await app.keyboard.press("mod+shift+b");
  await app.waitFor("label:Scene");
  await app.waitFor("label:Show the stage");
  await app.keyboard.press("mod+shift+b");
  await app.press("label:Full screen");
  await app.waitUntil(() => !app.shows("label:Workspace"));
  await app.keyboard.press("Escape");
  await app.waitFor("label:Scene");
  expect(app.layout("role:tablist[Editor]")).toEqual(script);
  expect(place()).toBe(caret);
  expect(sizes()).toEqual({ drawer: 260, page: 640, stage: 580 });
});

test("the outline and the foot of the window agree on what is saved", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, read, write } = studio;
  const file = "scenes/ch01_post_office.scene.md";
  const [scene, dirty] = ["label:/^The Last Day of the Post Office, 26 lines$/", "label:/^The Last Day of the Post Office, 26 lines, not saved yet$/"];
  await app.waitFor(scene);
  expect(app.shows("label:Not saved yet")).toBe(false);
  await app.press("text:/^Forty years/");
  await app.keyboard.press("end");
  await app.keyboard.press("x");
  await app.waitFor(dirty);
  await app.waitFor("label:Not saved yet");
  await app.keyboard.press("mod+s");
  await app.waitFor(scene);
  expect(app.shows("label:Not saved yet")).toBe(false);
  // Another program was there first: nothing is written over, and both say so.
  await app.keyboard.press("y");
  await app.waitFor(dirty);
  await write(file, `${await read(file)}\n`);
  await app.keyboard.press("mod+s");
  await app.wait(300);
  await app.waitFor(dirty);
  await app.waitFor("label:Not saved yet");
});

for (const there of [true, false]) {
  test(`the keys hide a stage only where one stands beside something, ${there ? "with" : "without"} it to begin with`, async () => {
    /** What is remembered of the two stages. */
    const kept = () => {
      const { stage, preview } = JSON.parse(studio.app.storage()["studio"]!);
      return { stage, preview };
    };
    const press = () => studio.app.keyboard.press("mod+shift+b");
    studio = await openBand({ reducedMotion: true }, { stage: there, preview: there });
    const { app } = studio;
    const texts = async () => {
      // Where it was left: at the languages, or at one of them.
      await app.press("Bible");
      await app.wait(100);
      if (!app.shows("label:Texts in 简体中文")) await app.press("label:/^简体中文, Texts, 378/");
      await app.waitFor("label:Texts in 简体中文");
      await app.wait(100);
    };
    // Nothing has a stage here.
    for (const go of [
      () => app.press("Story Map"),
      () => openBible(app, "Cast"),
      () => openBible(app, "Languages"),
      () => app.press("Look"),
    ]) {
      await go();
      await app.wait(100);
      await press();
      expect(kept()).toEqual({ stage: there, preview: there });
    }
    // Each of the two is by itself, whether its stage is there or not.
    await app.press("Write");
    expect(app.shows("id:stage")).toBe(there);
    await press();
    await app.waitUntil(() => app.shows("id:stage") === !there);
    expect(kept()).toEqual({ stage: !there, preview: there });
    await texts();
    expect(app.shows("id:stage")).toBe(there);
    await press();
    await app.waitUntil(() => app.shows("id:stage") === !there);
    expect(kept()).toEqual({ stage: !there, preview: !there });
    await app.press("Voices");
    await app.waitFor("label:Lines to record in 简体中文");
    await press();
    expect(kept()).toEqual({ stage: !there, preview: there });
    await app.press("Texts");

    // In a low window it is there once it is asked for, and that is not remembered.
    app.setViewport(1480, 740);
    await app.waitUntil(() => !app.shows("id:stage"));
    await app.press("Story Map");
    await press();
    await texts();
    expect(app.shows("id:stage")).toBe(false);
    await press();
    await app.waitFor("id:stage");
    await app.press("Story Map");
    await press();
    await texts();
    expect(app.shows("id:stage")).toBe(true);
    expect(kept()).toEqual({ stage: !there, preview: there });
    app.setViewport(1480, 920);
    await app.waitUntil(() => app.shows("id:stage") === there);

    // The game is opened again as it was left.
    await app.press("The Midnight Band");
    await app.press("Close the game");
    await app.press("label:/^Open .*Midnight Band$/");
    await app.waitFor("label:Find anything");
    await app.press("Write");
    await app.wait(100);
    expect(app.shows("id:stage")).toBe(!there);
    expect(kept()).toEqual({ stage: !there, preview: there });
  });
}
