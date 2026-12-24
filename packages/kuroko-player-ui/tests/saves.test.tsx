import { type App, expect, test } from "nsh/test";

import { begin, click, LINES, MENU, next, play } from "./play";

const AUTO = ["auto-1", "auto-2", "auto-3"].map((slot) => `com.example.test:save:${slot}`);
const autosaves = (app: App) => AUTO.filter((key) => key in app.storage());

/** Menus after each other, each with a line behind it. */
const MENUS = `@jump #menu1

${[1, 2, 3, 4, 5]
  .map((n) => `## menu${n}\nBefore ${n}.\n\n@choice\n- Yes ${n} -> @jump #after${n}\n- No ${n} -> @jump #after${n}\n\n## after${n}\nAfter ${n}.\n`)
  .join("\n")}`;

/** Reads up to the menu `n` and says yes there. */
async function answer(app: App, n: number): Promise<void> {
  await app.waitFor(`label:Before ${n}.`);
  await next(app);
  await app.press(`label:Yes ${n}`);
  await app.waitFor(`label:After ${n}.`);
}

test("the game saves at a menu by itself, and keeps the newest three", async () => {
  const app = await begin(MENUS);
  await app.waitFor("label:Before 1.");
  expect(autosaves(app)).toEqual([]);
  for (let n = 1; n <= 4; n++) {
    await answer(app, n);
    expect(autosaves(app)).toHaveLength(Math.min(n, 3));
    await next(app);
  }
  // The page of the newest save is open.
  await app.press("label:Load");
  expect(app.shows("label:Slot 1, empty")).toBe(false);
  // The newest is first, and no one writes on it or deletes one by mistake for another.
  await app.waitFor("text:/^Autosave 3/");
  expect(app.count("label:/^Autosave .:/")).toBe(3);
  expect(app.shows("label:Write a note on Autosave 1")).toBe(false);
  await app.press("label:/^Autosave 1:/");
  await app.press("label:Load this save? >> Load");
  await app.waitFor("label:Yes 4");

  // Saving is for the player's own pages.
  await app.press("label:Save");
  await app.waitFor("label:Slot 1, empty");
  expect(app.shows("role:tab[Auto]")).toBe(false);
});

test("nothing is lost where the player leaves", async () => {
  // Putting the app away and going to the title screen. What runs as the window closes runs after a headless app is
  // gone, so no test sees it.
  const ways: ((app: App) => Promise<void>)[] = [
    (app) => app.setLifecycle("background"),
    async (app) => {
      await app.keyboard.press("escape");
      await app.press("Title screen");
      await app.waitFor("text:/^The game saves where you are/");
      await app.press("Return");
      await app.waitFor("New game");
    },
  ];
  for (const leave of ways) {
    const app = await begin(LINES);
    await next(app);
    await app.waitFor("label:The second line.");
    await leave(app);
    await app.waitUntil(() => autosaves(app).length === 1);
    const again = await play(LINES, { storage: app.storage() });
    await again.press("Continue");
    await again.waitFor("label:The second line.");
    // The device has it already.
    await again.setLifecycle("background");
    expect(autosaves(again)).toHaveLength(1);
  }
});

test("a player who wants no autosaves gets none", async () => {
  const app = await begin(LINES);
  await next(app);
  await app.press("label:Config");
  await app.press("label:/^Autosave/");
  await app.press("role:tab[Load]");
  await app.press("role:tab[Auto]");
  await app.waitFor("Autosave is off. You can turn it on in the settings.");
  await app.setLifecycle("background");
  expect(autosaves(app)).toEqual([]);
  await app.press("Title screen");
  await app.waitFor("What you read since your last save is not kept.");
});

test("a player goes from choice to choice", async () => {
  const app = await begin(MENUS);
  await app.waitFor("label:Before 1.");
  await app.press("label:Last choice");
  await app.waitFor("There is no earlier choice.");
  await answer(app, 1);
  await app.press("label:Last choice");
  await app.waitFor("label:Yes 1");
  await app.press("label:No 1");
  await app.waitFor("label:After 1.");
  await next(app);
  await answer(app, 2);
  await next(app);
  await app.keyboard.press("shift+pageup");
  await app.waitFor("label:Yes 2");
  await app.keyboard.press("shift+pageup");
  await app.waitFor("label:Yes 1");
  // Forward it goes only as far as was read.
  await app.press("label:Yes 1");
  await app.waitFor("label:After 1.");
  await app.keyboard.press("shift+pagedown");
  await app.waitFor("label:Yes 2");
  await app.press("label:Yes 2");
  await app.waitFor("label:After 2.");
  await app.press("label:Next choice");
  await app.waitFor("label:Before 3.");
});

test("a choice that is too far back is loaded", async () => {
  const lines = Array.from({ length: 205 }, (_, i) => `Line ${i}.`).join("\n\n");
  const app = await begin(`${MENU}\n${lines}`);
  await next(app);
  await app.press("label:The blue one");
  await app.waitFor("label:You took the blue one.");
  await app.press("label:Config");
  await app.press("label:/^Skip unread text/");
  await app.keyboard.press("escape");
  await app.keyboard.press("f");
  await app.waitFor("label:Line 204.", { timeout: 30000 });
  await app.keyboard.press("shift+pageup");
  await app.waitFor("Load the save at the last choice?");
  await app.press("label:Load the save at the last choice? >> Load");
  await app.waitFor("label:The red one");
});

test("skipping goes on after a choice, for who wants it", async () => {
  const app = await begin(MENUS);
  await answer(app, 1);
  await next(app);
  await answer(app, 2);
  await next(app);
  await app.press("label:Config");
  await app.press("label:/^Keep skipping after a choice/");
  await app.keyboard.press("escape");
  await app.keyboard.press("shift+pageup");
  await app.keyboard.press("shift+pageup");
  await app.waitFor("label:Yes 1");
  // A choice that nobody skipped to does not start it.
  await app.press("label:Yes 1");
  await app.clock!.runFor(1000);
  expect(app.shows("label:After 1.")).toBe(true);
  await app.press("label:Skip");
  await app.waitFor("label:Yes 2");
  await app.press("label:Yes 2");
  await app.waitFor("label:Before 3.", { timeout: 2000 });
});

test("a save takes a note, and is safe while it is locked", async () => {
  const app = await begin(LINES);
  await app.press("label:Save");
  await app.press("id:slot-1");
  await app.waitFor("Saved");
  await app.press("label:Write a note on Slot 1");
  await app.waitFor("A note on Slot 1");
  await app.type("label:Note", "Before the quarrel");
  await app.submit("label:Note");
  await app.waitFor("label:/^Slot 1: .*Before the quarrel/");
  await app.press("label:Lock Slot 1");
  await app.waitFor("label:/^Slot 1: .*locked$/");
  expect(app.enabled("label:Delete Slot 1")).toBe(false);
  await app.press("id:slot-1");
  await app.waitFor("This save is locked. Unlock it first.");
  expect(app.shows("Overwrite Slot 1?")).toBe(false);

  const again = await play(LINES, { storage: app.storage() });
  await again.press("Load");
  await again.waitFor("Before the quarrel");
  await again.press("label:Lock Slot 1");
  await again.waitUntil(() => again.enabled("label:Delete Slot 1"));
  // The note stays, and can be written anew.
  await again.press("label:Write a note on Slot 1");
  await again.waitUntil(() => again.value("label:Note") === "Before the quarrel");
  await again.clear("label:Note");
  await again.press("Save note");
  await again.waitUntil(() => !again.shows("Before the quarrel"));
});

/** The saves of a game, as the player exports them. */
async function exported(app: App): Promise<string> {
  const made: string[] = [];
  const again = await play(LINES, {
    storage: app.storage(),
    modules: {
      "nsh/desktop": { "FileDialog.saveFile": ({ fileName }: { fileName: string }) => fileName },
      "fs/promises": { writeFile: (path: string, text: string) => void made.push(path, text) },
    },
  });
  await again.press("Load");
  await again.press("Export…");
  await again.waitFor("Saves exported");
  expect(made[0]).toBe("Test Game.saves.json");
  return made[1]!;
}

const picked = (text: string) => [{ name: "saves.json", data: new TextEncoder().encode(text) }];

test("saves go to another device", async () => {
  const app = await begin(LINES);
  await next(app);
  await app.press("label:Save");
  await app.press("id:slot-1");
  await app.waitFor("Saved");
  await app.press("label:Write a note on Slot 1");
  await app.type("label:Note", "Mine");
  await app.press("Save note");
  const file = await exported(app);

  // That one is used already: nothing there is replaced.
  const there = await begin(LINES);
  await there.press("label:Save");
  await there.press("id:slot-1");
  await there.waitFor("Saved");
  await there.press("role:tab[Load]");
  there.onPick(() => null);
  await there.press("Import…");
  there.onPick(() => picked(file));
  await there.press("Import…");
  await there.waitFor("Saves imported: 1");
  await there.waitFor("Mine");
  await there.press("id:slot-2");
  await there.press("label:Load this save? >> Load");
  await there.waitFor("label:The second line.");
  await there.press("label:Load");
  await there.press("Import…");
  await there.waitFor("You have all of these saves already.");

  // What is no file of saves changes nothing.
  const before = there.storage();
  const other = JSON.stringify({ ...JSON.parse(file), game: "com.example.other", title: "Another Game" });
  for (const [text, says] of [
    ["{}", "Not imported: this is no file of saves, or it is damaged."],
    [file.slice(0, -30), "Not imported: this is no file of saves, or it is damaged."],
    [other, "Not imported: these saves are from “Another Game”."],
  ] as const) {
    there.onPick(() => picked(text));
    await there.press("Import…");
    await there.waitFor(says);
  }
  expect(there.storage()).toEqual(before);
});

test("a click goes on after a menu was left", async () => {
  const app = await begin(LINES);
  await app.press("label:Load");
  await app.press("role:tab[Auto]");
  await app.waitFor("text:/^Nothing here yet/");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("role:dialog"));
  await app.clock!.runFor(3000);
  await click(app);
  await app.waitFor("label:The second line.");
});
