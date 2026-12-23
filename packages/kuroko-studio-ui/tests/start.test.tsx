import { lstat, mkdir, readdir, readFile, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, open, type App, test } from "nsh/test";

import { clear, GAMES, openStudio, picture } from "./game";

let place: string;
let app: App;
beforeEach(async () => {
  place = `${GAMES}/${crypto.randomUUID()}`;
  await mkdir(place, { recursive: true });
});
afterEach(async () => {
  app.dispose();
  await clear(place);
});

const start = async (recents: object[], options: object = {}) => {
  app = await open("../App.tsx", {
    platform: "windows",
    width: 1480,
    height: 920,
    reducedMotion: true,
    ...options,
    storage: { studio: JSON.stringify({ scheme: "light", recents }) },
  });
  await app.waitFor("New game");
};
const recents = () => JSON.parse(app.storage()["studio"]!).recents as { folder: string; title: string; opened?: number }[];
const DAY = 86_400_000;

/** A game that is only as much as the start screen reads. */
async function game(name: string, title: string): Promise<string> {
  const folder = `${place}/${name}`;
  await mkdir(folder, { recursive: true });
  const manifest = { format_version: 1, id: `app.${name}`, title, version: "0.1.0", entry_scene: "ch01" };
  await writeFile(`${folder}/kuroko.json`, JSON.stringify(manifest));
  return folder;
}

test("the first time there are three ways to a game", async () => {
  await start([]);
  await picture(app, "start-first");
  expect(app.shows("Recent games")).toBe(false);
  await app.waitFor("Open a folder");
  // The example comes with its own title, which goes when the story is to be an empty one.
  await app.press("Get the example");
  await app.waitUntil(() => app.value("role:dialog >> label:Title") === "The Last Lamp on Lantern Hill");
  await app.press("label:/^An empty story/");
  await app.waitUntil(() => !app.value("role:dialog >> label:Title"));
  expect(app.accessibility("role:button[Create]")!.disabled).toBe(true);
  await app.press("Cancel");
  await app.waitUntil(() => !app.shows("role:dialog"));
});

test("a new game is empty unless it is to be the example", async () => {
  await start([{ folder: await game("before", "Before"), title: "Before" }]);
  await app.press("New game");
  await app.type("role:dialog >> label:Title", "Before");
  // It would be in the way of one that is there.
  await app.waitFor("text:/^There is a folder of that name/");
  expect(app.accessibility("role:button[Create]")!.disabled).toBe(true);
  await picture(app, "start-taken");
  await app.clear("role:dialog >> label:Title");
  await app.type("role:dialog >> label:Title", "Tide Tables");
  await app.waitUntil(() => !app.accessibility("role:button[Create]")!.disabled);
  await app.press("Create");
  await app.waitFor("text:Something happens here.");
  expect(await readdir(`${place}/tide-tables/scenes`)).toEqual(["ch01.scene.md"]);
  expect(JSON.parse(await readFile(`${place}/tide-tables/kuroko.json`, "utf8")).title).toBe("Tide Tables");
  // Every part of it says what to do first.
  for (const [part, step] of [
    ["Cast", "New character"],
    ["Notes", "New page"],
    ["Variables", "New variable"],
    ["Look", "label:Noir"],
  ] as const) {
    await app.press(part);
    await app.waitFor(step);
    await picture(app, `empty-${part.toLowerCase()}`);
  }
  await app.press("Values on screen");
  await app.press("Make a variable first");
  await app.waitFor("New variable");
  await app.press("Share");
  await app.waitFor("Nothing is wrong, and every file is there");
  await app.keyboard.press("Escape");
  await app.press("Tide Tables");
  await app.press("Close the game");
  await app.waitFor("Recent games");
  expect(recents().map(({ title }) => title)).toEqual(["Tide Tables", "Before"]);

  await app.press("New game");
  await app.press("label:/^The example/");
  await app.press("Create");
  await app.waitFor("text:/^The post office on Lantern Hill/");
  expect((await readdir(`${place}/the-last-lamp-on-lantern-hill/scenes`)).length > 1).toBe(true);
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("Recent games");
});

test("the games of before are there by their covers", async () => {
  await start([
    { folder: await game("tide", "Tide Tables"), title: "Tide Tables", opened: Date.now() },
    { folder: await game("snow", "Snow Line"), title: "Snow Line", opened: Date.now() - DAY },
    { folder: await game("ferry", "The Last Ferry"), title: "The Last Ferry", opened: Date.now() - 4 * DAY },
    { folder: `${place}/moved`, title: "Moved Away", opened: Date.now() - 9 * DAY },
    { folder: await game("old", "Before There Were Days"), title: "Before There Were Days" },
  ]);
  for (const line of ["Today · tide", "Yesterday · snow", "4 days ago · ferry", "old"]) await app.waitFor(line);
  // One whose folder is gone says so, and can be taken off the list.
  await app.waitFor("Its folder is not there any more");
  expect(app.accessibility("label:Open Moved Away")!.disabled).toBe(true);
  await picture(app, "start-recent");
  await app.press("label:Take Moved Away off the list");
  await app.waitUntil(() => !app.shows("Moved Away"));
  expect(recents().length).toBe(4);
  // Only off the list: nothing is deleted.
  await app.press("label:Take Snow Line off the list");
  await app.waitUntil(() => !app.shows("Snow Line"));
  expect((await lstat(`${place}/snow/kuroko.json`)).isDirectory()).toBe(false);
});

test("a game has its new title on the list after it is closed", async () => {
  const studio = await openStudio({ reducedMotion: true });
  app = studio.app;
  try {
    await app.press("Share");
    await app.waitFor("label:Title of the game");
    await app.clear("label:Title of the game");
    await app.type("label:Title of the game", "The First Lamp");
    await app.submit("label:Title of the game");
    await app.keyboard.press("Escape");
    await app.press("The First Lamp");
    await app.press("Close the game");
    await app.waitFor("label:Open The First Lamp");
    expect(recents().map(({ title }) => title)).toEqual(["The First Lamp"]);
    // Its folder, dropped on the window, opens it as well.
    await app.dropFiles("text:Recent games", [`file:///${studio.folder}`]);
    await app.waitFor("label:Find anything");
  } finally {
    await studio.end();
  }
});
