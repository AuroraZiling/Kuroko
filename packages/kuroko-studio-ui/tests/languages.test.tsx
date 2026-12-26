import { mkdir, readdir, readFile, writeFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { openBand, openBible, type Opened, openStudio, picture, said, until } from "./game";

let studio: Opened;
afterEach(() => studio.end());

async function openLanguages(): Promise<void> {
  studio = await openStudio({ reducedMotion: true });
  await openBible(studio.app, "Languages");
  await studio.app.waitFor("label:Add a language");
}

/** How many stops back the words are from the button that fills the screen with the stage. In a window a disabled button is none. */
const WORDS_FROM_FULL = { headless: 7, window: 6 };
/** The first line of the example, and its translation. */
const FIRST = { file: "scenes/night1.scene.md", key: "night1_001" };

/** Opens the example's Chinese, with its first line on the stage. */
async function openChinese(): Promise<{ scene: string; line: string }> {
  // The stage is as large as the game: a test finds a view where it would be without the frame that fits it in.
  studio = await openBand({ reducedMotion: true }, { sizes: { review: 1312 } });
  const { app, read } = studio;
  app.setViewport(2140, 1200);
  await openBible(app, "Languages");
  await app.press("label:/^简体中文, Texts, 385/");
  await app.waitFor("label:Texts in 简体中文");
  const line = JSON.parse(await read("locales/zh-CN.json")).beats[FIRST.key].text as string;
  await app.waitUntil(() => said(app).includes(line.slice(0, 6)));
  return { scene: await read(FIRST.file), line };
}

/** Adds Japanese, and gives every line its id. */
async function addJapanese(): Promise<void> {
  const { app } = studio;
  await app.press("text:Add a language");
  await app.type("label:Language", "ja");
  await app.press("日本語 (ja)");
  await app.press("Add");
  await app.press("Give them ids");
  await app.waitUntil(() => !app.shows("Give them ids"));
}

test("the game is translated beside the stage", async () => {
  await openLanguages();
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
  await app.press("Bible");
  await app.waitFor("Changed 1");
  await app.press("Changed 1");
  await app.press("text:来たんだ。");
  await app.press("It is still right");
  await app.waitFor("Changed");
  expect((await file()).includes('"was"')).toBe(false);
});

test("recordings are taken in by their names", async () => {
  await openLanguages();
  const { app, folder } = studio;
  await app.press("label:/^English, Voices/");
  await app.press("Give them ids");
  await app.press("label:What to do with these recordings");
  await app.waitFor("Take recordings in…");
  await app.keyboard.press("escape");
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

test("a press on a translated line opens its translation, and no script changes", async () => {
  const { scene, line } = await openChinese();
  const { app, read } = studio;
  const before = JSON.parse(await read("locales/zh-CN.json"));
  // No text of the table is chosen yet: the stage alone says which one is meant.
  const words = "id:stage >> label:/^(Change the words|Translate this line)$/";
  await app.waitFor(words);
  await app.press(words);
  await app.waitFor("label:Translate");
  await app.waitUntil(() => app.value("label:In 简体中文") === line);
  await app.keyboard.press("end");
  await app.keyboard.press("x");
  await app.keyboard.press("mod+s");
  await until(app, async () => JSON.parse(await read("locales/zh-CN.json")).beats[FIRST.key].text !== line);
  const after = JSON.parse(await read("locales/zh-CN.json"));
  expect(after.beats[FIRST.key].text.replace("x", "")).toBe(line);
  before.beats[FIRST.key].text = after.beats[FIRST.key].text;
  expect(after).toEqual(before);
  expect(await read(FIRST.file)).toBe(scene);
  expect(app.shows("label:Texts in 简体中文")).toBe(true);
  // Escape leaves what was typed since, and the text stays open.
  await app.keyboard.press("y");
  await app.keyboard.press("escape");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(JSON.parse(await read("locales/zh-CN.json"))).toEqual(after);
  await app.waitFor("label:Translate");
});

test("a line that the list leaves out is told of, and opens when it is asked for", async () => {
  const { scene } = await openChinese();
  const { app, read } = studio;
  const locale = await read("locales/zh-CN.json");
  await app.press("text:/^They're all in but one/");
  await app.waitFor("label:Translate");
  await app.type("label:Find a text", "Two miles");
  // Some other line is on the stage, which the search does not find.
  await app.press("label:On to the next line");
  await app.press("id:stage >> label:Translate this line");
  await app.waitFor("The list leaves this line out");
  expect(app.value("label:Find a text")).toBe("Two miles");
  expect(app.shows("label:In 简体中文")).toBe(false);
  await app.keyboard.press("x");
  await app.press("Show it in the list");
  await app.waitFor("label:In 简体中文");
  expect(app.value("label:Find a text")).toBe("");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(await read(FIRST.file)).toBe(scene);
  expect(await read("locales/zh-CN.json")).toBe(locale);
});

test("the stage beside the voices is only looked at", async () => {
  const { scene } = await openChinese();
  const { app, read } = studio;
  await app.press("Voices");
  await app.waitFor("label:Lines to record in 简体中文");
  expect(app.count("id:stage >> label:/^(Change the words|Translate this line)$/")).toBe(0);
  expect(app.count("id:stage >> label:/^(Background|Event picture): /")).toBe(0);
  await app.press("id:stage");
  await app.keyboard.press("x");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(await read(FIRST.file)).toBe(scene);
});

test("the smallest window has the text first, with the list and the stage a press away", async () => {
  const kept = { sizes: { parts: 240, page: 700, stage: 560, queue: 600, review: 800 } };
  studio = await openBand({ reducedMotion: true }, kept);
  const { app } = studio;
  const sizes = () => JSON.parse(app.storage()["studio"]!).sizes;
  await openBible(app, "Languages");
  await app.press("label:/^简体中文, Texts, 385/");
  await app.press("text:/^They're all in but one/");
  await app.waitFor("label:Translate");
  await app.waitFor("2 of 385 in the list");
  const wide = app.layout("label:Texts in 简体中文")!;
  const inside = (...parts: string[]) => {
    for (const part of parts) {
      const { x, y, width, height } = app.layout(part)!;
      expect(x >= 0 && x + width <= 1024 && y + height <= 640).toBe(true);
    }
  };
  app.setViewport(1024, 640);
  await app.wait(100);
  await app.waitUntil(() => !app.shows("id:stage"));
  inside("label:Texts in 简体中文", "label:In 简体中文", "label:Show the stage", "label:Language: 简体中文", "label:What to do with these texts");
  expect(app.value("label:In 简体中文")).toBe("都进港了，只差一条。");
  await picture(app, "small-texts");
  // The stage comes over the text, which stays.
  await app.press("label:Show the stage");
  await app.waitFor("id:stage");
  await app.wait(100);
  inside("id:stage", "label:In 简体中文");
  expect(app.value("label:In 简体中文")).toBe("都进港了，只差一条。");
  await app.waitFor("2 of 385 in the list");
  await picture(app, "small-texts-stage");
  // All of it is translated, which an empty list says.
  await app.press("To translate");
  await app.waitFor("Everything is translated");
  await app.press("All");
  // The other languages are a press away.
  await app.press("label:Language: 简体中文");
  await app.wait(200);
  await picture(app, "small-languages");
  await app.press("English");
  await app.waitFor("label:Lines to record in English");
  await app.press("text:/^Two miles/");
  await app.waitFor("label:The line");
  inside("label:The line", "label:Lines to record in English");
  await picture(app, "small-voices");
  // Back in a large window everything is as it was, with the stage that was there.
  await app.press("label:Hide the stage");
  await app.press("label:Languages >> nth=1");
  await app.waitFor("label:Add a language");
  await app.press("label:/^简体中文, Texts, 385/");
  await app.waitFor("2 of 385 in the list");
  app.setViewport(1480, 920);
  await app.wait(100);
  await app.waitFor("id:stage");
  expect(app.layout("label:Texts in 简体中文")!.x).toBe(wide.x);
  expect(sizes()).toEqual(kept.sizes);
});

test("the stage over a translation is not that of Write", async () => {
  await openChinese();
  const { app } = studio;
  await app.press("label:Hide the stage");
  await app.waitUntil(() => !app.shows("id:stage"));
  await app.press("Write");
  await app.waitFor("id:stage");
  await app.press("label:Hide the stage");
  await app.waitUntil(() => !app.shows("id:stage"));
  await app.press("Bible");
  await app.press("label:Show the stage");
  await app.waitFor("id:stage");
  await app.press("Write");
  await app.waitFor("label:Show the stage");
  expect(app.shows("id:stage")).toBe(false);
});

test("texts are gone through one after the other, whatever the list has", async () => {
  const { scene } = await openChinese();
  const { app, read } = studio;
  const { beats } = JSON.parse(await read("locales/zh-CN.json")) as { beats: { [key: string]: { text: string } } };
  await app.type("label:Find a text", "harbor");
  await app.waitFor("text:/^\\d+ in the list$/");
  const count = Number(/^\d+/.exec(app.texts().find((text) => / in the list$/.test(text))!)![0]);
  expect(count).toBeGreaterThan(4);
  await app.press("id:review >> label:The next one");
  const open = () => app.texts().map((text) => /^beat:(\S+) · scenes\//.exec(text)?.[1]).find(Boolean)!;
  const seen: string[] = [];
  for (let number = 1; number <= 4; number += 1) {
    await app.waitFor(`${number} of ${count} in the list`);
    const key = open();
    seen.push(key);
    await app.waitUntil(() => app.value("label:In 简体中文") === beats[key]!.text);
    await app.keyboard.press("end");
    await app.keyboard.press("x");
    await app.keyboard.press("mod+enter");
  }
  expect(new Set(seen).size).toBe(4);
  await app.waitFor(`5 of ${count} in the list`);
  await app.keyboard.press("mod+shift+enter");
  await app.waitFor(`4 of ${count} in the list`);
  expect(open()).toBe(seen[3]!);
  expect(app.value("label:Find a text")).toBe("harbor");
  await app.keyboard.press("mod+s");
  await until(app, async () => JSON.parse(await read("locales/zh-CN.json")).beats[seen[3]!].text !== beats[seen[3]!]!.text);
  // Each has what was written into it, and nothing else has changed.
  const after = JSON.parse(await read("locales/zh-CN.json")).beats as typeof beats;
  for (const key of seen) beats[key]!.text += "x";
  expect(after).toEqual(beats);
  expect(await read(FIRST.file)).toBe(scene);
});

test("an empty list says why", async () => {
  await openLanguages();
  const { app } = studio;
  await addJapanese();
  await app.type("label:Find a text", "nobody says this");
  await app.waitFor("Nothing here has “nobody says this”");
  await app.press(`text:/^To translate \\d/`);
  await app.waitFor("No other text has it either.");
  await app.press("Clear the search");
  await app.waitFor("label:Texts in 日本語");
  expect(app.value("label:Find a text")).toBe("");
  // Nothing has changed, but there is much to do.
  await app.press("Changed");
  await app.waitFor("Nothing has changed since it was translated");
  await app.waitFor("There is still something under “To translate”.");
  // One is translated: the search finds it under all of them alone.
  await app.press("text:/^To translate \\d/");
  await app.press("text:/You came/");
  await app.type("label:In 日本語", "来たんだ。");
  await app.keyboard.press("mod+s");
  await app.press("Changed");
  await app.press("text:/^To translate \\d/");
  await app.type("label:Find a text", "来たんだ");
  await app.waitFor("One text under “All” has it.");
  await app.press("Look in all of them");
  await app.waitFor("text:来たんだ。");
});

/** Every file of the game that is text, by its path. */
async function texts(folder: string, under = ""): Promise<Map<string, string>> {
  const all = new Map<string, string>();
  for (const entry of await readdir(`${folder}/${under}`, { withFileTypes: true })) {
    const path = `${under}${entry.name}`;
    if (entry.isDirectory()) {
      if (!entry.name.startsWith(".")) for (const [name, text] of await texts(folder, `${path}/`)) all.set(name, text);
    } else if (/\.(md|json|yaml|yml|tsx|csv|txt)$/.test(entry.name)) all.set(path, await readFile(`${folder}/${path}`, "utf8"));
  }
  return all;
}

test("from one workspace to the next, each edit is in its own file and the caret stays", async () => {
  const { line } = await openChinese();
  const { app, folder, read } = studio;
  const before = await texts(folder);
  expect(before.size).toBeGreaterThan(10);
  const changed = async () => {
    const now = await texts(folder);
    return [...new Set([...before.keys(), ...now.keys()])].filter((path) => before.get(path) !== now.get(path)).sort();
  };

  // A translation is reviewed…
  await app.press("id:stage >> label:/^(Change the words|Translate this line)$/");
  await app.waitUntil(() => app.value("label:In 简体中文") === line);
  await app.keyboard.press("end");
  await app.keyboard.press("x");
  await app.keyboard.press("mod+s");
  await until(app, async () => JSON.parse(await read("locales/zh-CN.json")).beats[FIRST.key].text !== line);
  expect(await changed()).toEqual(["locales/zh-CN.json"]);

  // …and the script goes on where it was left.
  await app.press("Write");
  await app.waitFor("label:Scene");
  const place = () => app.texts().find((text) => / · Beat \d+$/.test(text));
  await app.press("text:/^The last bus leaves you/ >> nth=0");
  await app.wait(200);
  const caret = place();
  expect(caret).toMatch(/^night1 · #start · Beat [2-9]$/);

  // A branch is followed on the story map.
  await app.press("Story Map");
  await app.type("label:Find a part", "ship channel");
  await app.waitFor("1 part");
  await app.keyboard.press("Enter");
  await app.waitFor("id:route >> text:One Night Left");
  await app.press("id:route >> label:/^4, Go home early/");
  await app.waitFor("id:route >> text:Ending: Dead Air");
  expect(await changed()).toEqual(["locales/zh-CN.json"]);

  // A screen is arranged.
  await app.press("Look");
  await app.press("Arrangement");
  await app.waitFor("label:Move: The title");
  await app.drag("label:Move: The title", { x: 40, y: 40 });
  await until(app, async () => JSON.parse(await read("theme.json")).layout?.title !== undefined);
  expect(await changed()).toEqual(["locales/zh-CN.json", "theme.json"]);
  const [theme, was] = [JSON.parse(await read("theme.json")), JSON.parse(before.get("theme.json")!)];
  delete theme.layout;
  delete was.layout;
  expect(theme).toEqual(was);

  await app.press("Write");
  await app.waitFor("label:Scene");
  expect(place()).toBe(caret);
});

test("a line pressed on a stage that fills the screen opens its translation", async () => {
  const { scene, line } = await openChinese();
  const { app, read } = studio;
  const translate = "id:stage >> label:Translate this line";
  const place = () => app.texts().find((text) => / · Beat \d+$/.test(text));
  const file = () => read("locales/zh-CN.json");
  const [before, beat] = [await file(), place()];
  const fill = async () => {
    await app.press("label:Full screen");
    await app.waitFor("label:Leave the full screen");
    expect(app.shows("label:Workspace")).toBe(false);
  };
  /** The form is there, with the keyboard in it. */
  const opened = async () => {
    await app.waitFor("label:Workspace");
    await app.waitUntil(() => app.value("label:In 简体中文") === line);
    await app.wait(300);
    expect(app.shows("label:Full screen")).toBe(true);
    await app.keyboard.press("end");
    await app.keyboard.press("x");
    expect(app.value("label:In 简体中文")).toBe(`${line}x`);
    // What was not kept is gone, and nothing of it was written.
    await app.keyboard.press("escape");
    await app.waitUntil(() => app.value("label:In 简体中文") === line);
    expect(place()).toBe(beat);
    expect(await file()).toBe(before);
  };
  await fill();
  await app.press(translate);
  await opened();
  // The keys lead there as well: back over what is below the stage.
  await fill();
  const stops = WORDS_FROM_FULL[(await picture(app, "full")) ? "window" : "headless"];
  for (let tab = 0; tab < stops; tab++) await app.keyboard.press("shift+tab");
  await app.keyboard.press("enter");
  await opened();

  // One that the list leaves out is told of, and what is looked for stays.
  await app.type("label:Find a text", "harbor");
  await app.waitFor("text:/^\\d+ in the list$/");
  await fill();
  await app.press(translate);
  await app.waitFor("The list leaves this line out");
  expect(app.shows("label:Workspace")).toBe(true);
  expect(app.value("label:Find a text")).toBe("harbor");
  expect(place()).toBe(beat);

  // The voices are only listened to: nothing on that stage opens anything.
  await app.press("Voices");
  await app.waitFor("label:Lines to record in 简体中文");
  await fill();
  expect(app.count(translate)).toBe(0);
  await app.press("label:Leave the full screen");
  await app.waitFor("label:Workspace");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(await file()).toBe(before);
  expect(await read(FIRST.file)).toBe(scene);
});

test("a translation that cannot be kept stays where it was typed", async () => {
  await openChinese();
  const { app, read, write } = studio;
  const file = "locales/zh-CN.json";
  const before = await read(file);
  await app.press("id:review >> label:The next one");
  const key = app.texts().map((text) => /^beat:(\S+) · scenes\//.exec(text)?.[1]).find(Boolean)!;
  await app.clear("label:In 简体中文");
  await app.type("label:In 简体中文", "还没有保存的译文");
  // Another program is halfway through the file.
  await write(file, "{");
  await app.waitFor("text:/^\\d+ problems?$/");
  await app.waitFor("text:/^What you typed last is not lost/");
  await picture(app, "typed-and-unread");
  expect(await read(file)).toBe("{");
  await write(file, before);
  await app.waitFor("label:In 简体中文");
  expect(app.value("label:In 简体中文")).toBe("还没有保存的译文");
  expect(app.shows(`text:/^beat:${key} · scenes/`)).toBe(true);
  // The keyboard is in it as before.
  await app.keyboard.press("mod+enter");
  await until(app, async () => (await read(file)).includes("还没有保存的译文"));
  expect(JSON.parse(await read(file)).beats[key].text).toBe("还没有保存的译文");
});
