// What an author adds after the release: newer versions, patches and extra content.

import { type App, expect, test } from "nsh/test";

import { LINES, play } from "./play";

const beach = { id: "beach", title: "At the Beach", version: "1.0.0", problem: null };
const stranger = { id: "x", title: "Mystery", version: null, problem: { kind: "stranger", message: "it is not signed" } };

async function about(app: App): Promise<void> {
  await app.press("Settings");
  await app.waitFor("Reading");
}

test("the settings list extra content, and say why some is not used", async () => {
  const app = await play(LINES, { params: { packs: [beach, stranger] } });
  await app.waitFor("“Mystery” is not used. The settings say why.");
  await about(app);
  for (const text of ["Version 1.0.0", "At the Beach (1.0.0)", "Part of the game", "Mystery", "Not used: it is not from the makers of this game."]) {
    expect(app.shows(text)).toBe(true);
  }
  // Nobody said where newer versions are.
  expect(app.shows("Check for updates…")).toBe(false);
});

/** A game with updates; `found` is what there is of them, and `asked` what is done about it. */
async function updated(asked: unknown[], found: object | null, params: object = {}): Promise<App> {
  const updater = {
    checkForUpdate: async () => found,
    promptForUpdate: async (options: unknown) => void asked.push(options),
  };
  return play(LINES, { params: { updates: true, ...params }, modules: { "nsh/updater": updater } });
}

test("a player looks for a newer version", async () => {
  const asked: unknown[] = [];
  const app = await updated(asked, null);
  await about(app);
  await app.press("Check for updates…");
  await app.waitUntil(() => asked.length > 0);
  expect(asked).toEqual([{ quiet: false, locale: "en" }]);
});

test("a game with extra content is not updated before that is safe", async () => {
  const asked: unknown[] = [];
  const app = await updated(asked, { version: "2.0.0" }, { full: true });
  await about(app);
  await app.press("Check for updates…");
  await app.waitFor("Not updated, or extra content would be lost: the disk is full");
  expect(asked).toEqual([]);
});

test("a game without either says nothing of them", async () => {
  const app = await play(LINES);
  await about(app);
  expect(app.shows("This game")).toBe(false);
});
