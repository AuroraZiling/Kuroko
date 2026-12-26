import { lstat, mkdir, readdir, readFile, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, type App, test } from "nsh/test";

import { clear, GAMES, openApp, openBible, openStudio, picture, STARTER, until } from "./game";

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
  // The words that are looked for are English, whatever the computer speaks.
  app = await openApp({ reducedMotion: true, ...options, storage: { studio: JSON.stringify({ language: "en", scheme: "light", recents }) } });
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

/** Every file in `folder`, with when it was written. */
async function tree(folder: string, inside = ""): Promise<string[]> {
  const files: string[] = [];
  for (const name of (await readdir(`${folder}/${inside}`)).sort()) {
    const at = await lstat(`${folder}/${inside}${name}`);
    if (at.isDirectory()) files.push(...(await tree(folder, `${inside}${name}/`)));
    else files.push(`${inside}${name} ${at.mtimeMs}`);
  }
  return files;
}

test("the first time the example is there to be played, or to begin with", async () => {
  await start([]);
  await picture(app, "start-first");
  expect(app.shows("Recent games")).toBe(false);
  await app.waitFor("Open a folder");
  await app.waitFor("text:The Last Lamp on Lantern Hill");
  // The example comes with its own title, which goes when the story is to be an empty one.
  await app.press("Create from example");
  await app.waitUntil(() => app.value("role:dialog >> label:Title") === "The Last Lamp on Lantern Hill");
  await app.press("label:/^An empty story/");
  await app.waitUntil(() => !app.value("role:dialog >> label:Title"));
  expect(app.accessibility("role:button[Create]")!.disabled).toBe(true);
  await app.press("Cancel");
  await app.waitUntil(() => !app.shows("role:dialog"));
});

test("the example is played before any game is made, and leads to a game that begins with it", async () => {
  await start([]);
  const before = await tree(STARTER);
  await app.press("Play sample");
  await app.waitFor("id:player");
  await app.waitFor("text:The example, just to be played. No game is made");
  await app.press("id:player >> New game");
  await app.waitFor("id:player >> label:Q.Save");
  // It asks for no place, and leaves nothing behind that is a game.
  expect(app.shows("role:dialog")).toBe(false);
  await app.keyboard.press("shift+f5");
  await app.waitUntil(() => !app.shows("id:player"));
  expect(recents()).toEqual([]);
  expect(await readdir(place)).toEqual([]);

  // The keyboard is back where it was, and plays it again.
  await app.wait(100);
  await app.keyboard.press("Enter");
  await app.waitFor("id:player");
  // From within it as well: a copy that is the writer's own.
  await app.press("Create from example");
  await app.waitUntil(() => app.value("role:dialog >> label:Title") === "The Last Lamp on Lantern Hill");
  expect(app.shows("id:player")).toBe(false);
  await app.press("Cancel");
  expect(await tree(STARTER)).toEqual(before);
});

test("an empty game says what to do first, until it was done or sent away", async () => {
  await start([{ folder: await game("before", "Before"), title: "Before" }]);
  const make = async (title: string) => {
    await app.press("New game");
    await app.type("role:dialog >> label:Title", title);
    await app.waitUntil(() => !app.accessibility("role:button[Create]")!.disabled);
    await app.press("Create");
    await app.waitFor("text:Something happens here.");
  };
  await make("Tide Tables");
  await app.waitFor("label:First steps");
  // The first leads into the line that is there.
  await app.press("label:Write a line");
  await app.type("label:Scene", "The tide is out. ");
  await app.waitFor("label:Write a line, done");
  expect(app.shows("label:Add a picture, done")).toBe(false);
  // Playing is no step that waits for the others.
  await app.press("label:First steps >> label:Play from here");
  await app.waitFor("id:player");
  await app.press("Back to Studio");
  await app.waitUntil(() => !app.shows("id:player"));
  await app.waitFor("label:Play from here, done");
  // With a picture there is nothing left to say.
  await app.keyboard.press("mod+s");
  await mkdir(`${place}/tide-tables/assets/bg`, { recursive: true });
  await writeFile(`${place}/tide-tables/assets/bg/pier.png`, await readFile(`${STARTER}/assets/bg/hill.png`));
  await until(app, () => !app.shows("label:First steps"));
  await until(app, () => JSON.parse(app.storage()["studio"]!).first === null);

  await app.press("Tide Tables");
  await app.press("Close the game");
  await make("Snow Line");
  await app.press("label:Dismiss the first steps");
  await app.waitUntil(() => !app.shows("label:First steps"));
  await app.press("Snow Line");
  await app.press("Close the game");
  await app.press("label:Open Snow Line");
  await app.waitFor("label:Scene");
  expect(app.shows("label:First steps")).toBe(false);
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
  ] as const) {
    await openBible(app, part);
    await app.waitFor(step);
    await picture(app, `empty-${part.toLowerCase()}`);
  }
  await app.press("Look");
  await app.waitFor("label:Noir");
  await app.press("HUD");
  await app.press("Make a variable first");
  await app.waitFor("New variable");
  await app.press("Export");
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
  // It knows what to do already, and is the writer's own: what is written stays.
  expect(app.shows("label:First steps")).toBe(false);
  await app.press("text:/^The post office on Lantern Hill/");
  await app.type("label:Scene", "At last. ");
  await app.keyboard.press("mod+s");
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("Recent games");
  await app.press("label:Open The Last Lamp on Lantern Hill");
  await app.waitFor("text:/At last\\. /");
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
    await app.press("Export");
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
