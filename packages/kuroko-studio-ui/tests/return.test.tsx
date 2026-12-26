import { mkdir, readFile, unlink, writeFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { clear, copied, openBand, openBible, type Opened, openStudio, picture, STARTER, until } from "./game";

// The way back: from every jump to where the writer was, and to the same place when the game is opened the next time.

const FILE = "scenes/ch01_post_office.scene.md";
let studio: Opened;
afterEach(() => studio.end());

const place = () => studio.app.texts().find((words) => /· Beat \d+$/.test(words)) ?? "";

/** Waits until the stage is there. */
async function stands(there: string) {
  await studio.app.waitUntil(() => place().startsWith(there), { timeout: 2000 }).catch(() => {});
  expect(place().slice(0, there.length)).toBe(there);
}

/** Leads the stage to the choice of the third night. */
async function toChoice() {
  const { app } = studio;
  await app.press("The Third Night");
  await app.press("One Night Left >> nth=0");
  await stands("night3 · #choice · Beat 1");
  for (let press = 0; press < 5 && !place().endsWith("Beat 3"); press += 1) {
    await app.press("label:On to the next line");
    await app.wait(200);
  }
  await stands("night3 · #choice · Beat 3");
}

/** Closes the game and opens it again. */
async function reopen(title: string, between: () => Promise<void> = async () => {}) {
  const { app } = studio;
  await app.press(`${title} >> nth=0`);
  await app.press("Close the game");
  await app.waitFor("Open a folder");
  await between();
  await app.press(`label:/^Open ?.*${title.split(" ").at(-1)}$/`);
  await app.waitFor("label:Find anything");
  await app.wait(400);
}

test("back leads through every jump to the words that were being written", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await mkdir(`${studio.folder}/world`, { recursive: true });
  await studio.write("world/hill.md", "---\ntitle: The hill\n---\n\n# The hill\n\nIt is steep.\n");
  expect(app.accessibility("label:Back to where you were")!.disabled).toBe(true);
  // In the middle of a line that is half written.
  await app.press("text:/^Forty years/");
  await app.keyboard.press("End");
  for (let step = 0; step < 6; step += 1) await app.keyboard.press("ArrowLeft");
  await app.type("label:Scene", "[one]");
  // From the search to another part, on to a character, to a page, and to the map.
  await app.keyboard.press("mod+k");
  await app.type("label:Find anything", "leave");
  await app.press("role:option >> nth=0");
  await openBible(app, "Notes");
  await app.press("Story Map");
  await app.wait(700);
  await app.press("Look");
  await app.waitFor("label:Noir");
  await picture(app, "return");
  await app.keyboard.press("alt+left");
  await app.waitUntil(() => app.accessibility("role:tab[Story Map]")?.selected === true);
  await app.press("label:Back to where you were");
  await app.waitFor("label:Page");
  await app.keyboard.press("alt+left");
  await app.waitFor("label:New character");
  await app.keyboard.press("alt+left");
  await app.waitUntil(() => app.accessibility("role:tab[Write]")?.selected === true);
  await app.keyboard.press("alt+left");
  await app.wait(300);
  // Nothing was looked for: the next letters stand beside the last ones.
  expect(app.accessibility("label:Back to where you were")!.disabled).toBe(true);
  await app.type("label:Scene", "[two]");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(await studio.read(FILE)).toContain("[one][two]");
  // And forward again, until there is nothing more.
  for (let step = 0; step < 5; step += 1) await app.press("label:Forward again");
  await app.waitFor("label:Noir");
  expect(app.accessibility("label:Forward again")!.disabled).toBe(true);
  // A closed game lets the index of its words go.
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("Open a folder");
});

test("typing, looking around and what the arrow keys pass is no jump", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("text:/^Forty years/");
  await app.type("label:Scene", "More. ");
  for (const key of ["ArrowDown", "ArrowDown", "ArrowUp", "End"]) await app.keyboard.press(key);
  await app.press("label:On to the next line");
  await app.press("Source");
  await app.press("Visual");
  await app.wait(200);
  expect(app.accessibility("label:Back to where you were")!.disabled).toBe(true);
  // A card still changes places in its row with the same keys.
  const before = await studio.read(FILE);
  await app.press("label:/^Background: post office/");
  await app.keyboard.press("alt+right");
  await app.keyboard.press("mod+s");
  await until(app, async () => (await studio.read(FILE)) !== before);
  const written = await studio.read(FILE);
  expect(written.indexOf("@bgm evening") < written.indexOf("@bg post_office")).toBe(true);
});

test("each game opens where it was closed", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  await toChoice();
  await app.press("Source");
  await app.wait(700);
  await reopen("The Midnight Band");
  await stands("night3 · #choice · Beat 3");
  expect(app.accessibility("role:tab[Source]")!.selected).toBe(true);
  // Nothing plays by itself, and nothing is written. What is remembered are places, and no words of the story.
  expect(app.shows("Saved")).toBe(true);
  expect(JSON.stringify(app.storage()).includes("night3")).toBe(true);
  expect(JSON.stringify(app.storage()).includes("on a last night")).toBe(false);
  // How the map was looked at, and what was looked for on it.
  await app.press("Story Map");
  await app.press("label:Zoom in");
  await app.press("label:Zoom in");
  await app.type("label:Find a part", "night");
  const level = () => app.texts().find((words) => /^\d+%$/.test(words));
  const near = level();
  await reopen("The Midnight Band");
  expect(app.accessibility("role:tab[Story Map]")!.selected).toBe(true);
  expect(level()).toBe(near);
  expect(app.value("label:Find a part")).toBe("night");
  // A review: its language, its filter and the text that is open.
  await openBible(app, "Languages");
  await app.press("label:/^简体中文, Texts, 378/");
  await app.waitFor("label:Texts in 简体中文");
  await app.type("label:Find a text", "last night");
  await app.press("text:/on a last night/");
  await app.waitFor("label:In 简体中文");
  const text = app.value("label:In 简体中文");
  await reopen("The Midnight Band");
  await app.waitFor("label:Texts in 简体中文");
  expect(app.value("label:Find a text")).toBe("last night");
  expect(app.value("label:In 简体中文")).toBe(text);
  await picture(app, "return-review");
});

test("a page of the notes opens at its line", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  await mkdir(`${studio.folder}/world`, { recursive: true });
  for (const name of ["mast", "sea"]) {
    const lines = Array.from({ length: 80 }, (_, line) => `Line ${line} of the ${name}.\n`);
    await studio.write(`world/${name}.md`, `---\ntitle: The ${name}\n---\n\n${lines.join("\n")}`);
  }
  await openBible(app, "Notes");
  await app.press("label:/^The sea/");
  await app.press("Edit");
  await app.type("label:Page", "");
  await app.keyboard.press("mod+End");
  await app.type("label:Page", "End.");
  // Another page and back: the next words stand beside the last ones, also after the game was closed.
  await app.press("label:/^The mast/");
  await app.wait(300);
  await app.press("label:Back to where you were");
  await app.wait(300);
  await app.type("label:Page", "Then.");
  await app.keyboard.press("mod+s");
  await until(app, async () => (await studio.read("world/sea.md")).endsWith("End.Then."));
  await reopen("The Midnight Band");
  expect(app.accessibility("label:/^The sea/")!.selected).toBe(true);
  await app.type("label:Page", "And more.");
  await app.keyboard.press("mod+s");
  await until(app, async () => (await studio.read("world/sea.md")).endsWith("End.Then.And more."));
});

test("two games have places of their own", async () => {
  const other = await copied(STARTER);
  try {
    studio = await openBand({ reducedMotion: true }, { recents: [{ folder: other.folder, title: "Lantern Hill" }] });
    const { app } = studio;
    await toChoice();
    const go = async (from: string, to: string) => {
      await app.press(`${from} >> nth=0`);
      await app.press("Close the game");
      await app.press(`label:/^Open ?.*${to}$/`);
      await app.waitFor("label:Find anything");
      await app.wait(300);
    };
    await go("The Midnight Band", "Lantern Hill");
    await app.press("label:/^Dusk on Lantern Hill/");
    await stands("ch02");
    const there = place();
    await go("The Last Lamp on Lantern Hill", "Midnight Band");
    await stands("night3 · #choice · Beat 3");
    await unlink(`${studio.folder}/scenes/night3.scene.md`);
    await go("The Midnight Band", "Lantern Hill");
    await stands(there);
    await go("The Last Lamp on Lantern Hill", "Midnight Band");
    await stands("night1 · #start");
    await app.press("The Midnight Band >> nth=0");
    await app.press("Close the game");
    await app.waitFor("New game");
  } finally {
    studio.app.dispose();
    await clear(other.place);
  }
});

test("what is gone leads to what it was a part of", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app, folder } = studio;
  const file = "scenes/night3.scene.md";
  await toChoice();
  await app.wait(700);
  // Lines were added above, by somebody else: it is the same line, further down.
  await reopen("The Midnight Band", async () => {
    const text = await readFile(`${folder}/${file}`, "utf8");
    await writeFile(`${folder}/${file}`, text.replace(/(## start[^\n]*\n)/, "$1\nA new line.\n\nAnd another.\n"));
  });
  await stands("night3 · #choice · Beat 3");
  // The line is gone, and its part is there.
  await reopen("The Midnight Band", async () => {
    const lines = (await readFile(`${folder}/${file}`, "utf8")).split("\n");
    const at = lines.findIndex((line) => line.startsWith("## choice"));
    const end = lines.findIndex((line, index) => index > at && line.startsWith("## "));
    lines.splice(at + 1, end - at - 1, "", "It is all another story now.", "");
    await writeFile(`${folder}/${file}`, lines.join("\n"));
  });
  await stands("night3 · #choice");
  // The scene is gone: the story starts where it starts.
  await reopen("The Midnight Band", () => unlink(`${folder}/${file}`));
  await stands("night1 · #start");
});
