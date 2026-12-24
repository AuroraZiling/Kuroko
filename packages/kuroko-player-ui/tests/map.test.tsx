import { expect, test } from "nsh/test";

import { begin, next, play } from "./play";

const STORY = `---
title: The harbour
---
## start | A morning
@bg pier "The pier"
The day begins.

@jump #walk

## walk
@set love += 1
You walk. {{love}}

@choice
- Again -> @jump #walk
- Home -> @jump #home
- Swim -> @jump #swim

## home | At home
The door is open.

@ending home "Home"

## swim | In the water
It is cold.

@ending cold "Cold"
`;
const MANIFEST = { flowchart: "visited", replays: [{ title: "The way home", scene: "main", first: "home" }] };
const params = { manifest: MANIFEST };


test("the map leads back to what the player read", async () => {
  const app = await play(STORY, { params });
  await app.press("Story map");
  await app.waitFor("What you read appears here.");
  await app.press("label:Close");
  await app.press("New game");
  await next(app);
  await app.waitFor("label:You walk. 1");
  await next(app);
  await app.press("Again");
  await app.waitFor("label:You walk. 2");
  await next(app);
  await app.press("Home");
  await app.waitFor("label:The door is open.");

  await app.keyboard.press("m");
  await app.waitFor("Read: 3 of 4");
  expect(app.shows("Endings: 0 of 2")).toBe(true);
  // What was not read is not there.
  expect(app.shows("In the water")).toBe(false);
  expect(app.accessibility("label:A morning")!.description).toContain("The harbour. The day begins.");
  expect(app.accessibility("label:At home")!.description).toContain("You are here");
  expect(app.accessibility("label:The harbour")!.description).toContain("Ways not taken: 1");
  await app.press("label:The harbour");
  await app.waitFor("Go back to “The harbour”?");
  await app.press("Go back");
  await app.waitFor("label:You walk. 2");
  expect(app.shows("Read: 3 of 4")).toBe(false);
});

test("the map is also a list, and the keys go around in both", async () => {
  // Without a window, NSH gives a view its keys only there.
  const app = await begin(STORY, { params, platform: "linux" });
  await next(app);
  await next(app);
  await app.press("Home");
  await app.waitFor("label:The door is open.");
  await app.keyboard.press("m");
  await app.waitFor("label:At home");
  // The tabs, the zoom buttons, then the one card that Tab stops at: where the story is.
  for (let i = 0; i < 7; i++) await app.keyboard.press("tab");
  await app.keyboard.press("left");
  await app.keyboard.press("left");
  await app.keyboard.press("right");
  await app.keyboard.press("enter");
  await app.waitFor("Go back to “The harbour”?");
  await app.press("Cancel");

  await app.press("List");
  await app.waitFor("The day begins.");
  const [first, second, third] = ["A morning", "The harbour", "At home"].map((title) => app.layout(`label:${title}`)!.y);
  expect(first! < second! && second! < third!).toBe(true);
  await app.press("label:A morning");
  await app.press("Go back");
  await app.waitFor("label:The day begins.");
  // The page stays as it was left.
  await app.keyboard.press("m");
  await app.waitFor("Read: 3 of 4");
  expect(app.shows("label:Zoom in")).toBe(false);
  await app.press("Map");
  await app.press("label:Zoom in");
  await app.press("label:Zoom out");
  await app.press("label:Show the whole map");
});

test("the way back outlives the game", async () => {
  const app = await begin(STORY, { params });
  await next(app);
  await app.clock!.runFor(3000);
  const storage = app.storage();
  expect(Object.keys(storage)).toContain("com.example.test:visits");
  const later = await play(STORY, { params, storage });
  await later.press("Story map");
  await later.press("label:The harbour");
  // Nothing is lost from the title screen: it does not ask.
  await later.waitFor("label:You walk. 1");
  // Without it the map still knows what was read.
  const { "com.example.test:visits": _, ...rest } = storage;
  const without = await play(STORY, { params, storage: rest });
  await without.press("Story map");
  await without.press("label:A morning");
  await without.waitFor("text:/^This part was read before/");
});

test("a map without its secrets, and a game without a map", async () => {
  const full = await begin(STORY, { params: { manifest: { flowchart: { show: "full", hidden: ["main#swim"] } } } });
  await full.keyboard.press("m");
  await full.waitFor("Read: 1 of 3");
  expect(full.shows("At home")).toBe(false);
  await full.keyboard.press("escape");
  const none = await begin(STORY);
  await none.keyboard.press("m");
  await none.keyboard.press("escape");
  await none.waitFor("Backlog");
  expect(none.shows("Story map")).toBe(false);
});

test("a scene is read again beside the story", async () => {
  const app = await play(STORY, { params });
  await app.press("Gallery");
  await app.press("Scenes");
  await app.waitFor("0 of 1");
  expect(app.shows("The way home")).toBe(false);
  await app.press("label:Close");
  await app.press("New game");
  await next(app);
  await next(app);
  await app.press("Home");
  await next(app);
  await app.waitFor("text:Home");
  await app.press("Title screen");
  await app.press("New game");
  await next(app);
  await app.waitFor("label:You walk. 1");

  await app.keyboard.press("escape");
  await app.press("Gallery");
  await app.waitFor("1 of 1");
  await app.press("label:The way home");
  await app.waitFor("label:The door is open.");
  // Nothing of it is saved, and the way out is where the saves are.
  await app.keyboard.press("s");
  await app.waitFor("Nothing in a replay is saved.");
  await app.keyboard.press("f5");
  expect(app.shows("Quick save") || app.shows("Load")).toBe(false);
  await app.keyboard.press("escape");
  await app.waitFor("Text speed");
  expect(app.shows("label:Gallery")).toBe(false);
  await app.press("label:Back to the story");
  await next(app);
  // It is over: the gallery is back, over the story as it was.
  await app.waitFor("1 of 1");
  await app.press("label:Back to the story");
  await app.waitFor("label:You walk. 1");

  await app.keyboard.press("escape");
  await app.press("Gallery");
  await app.press("label:The way home");
  await app.waitFor("label:The door is open.");
  await app.press("label:End");
  await app.waitFor("1 of 1");
  await app.press("Title screen");
  await app.press("Return");
  await app.press("Gallery");
  await app.press("label:The way home");
  await app.waitFor("label:The door is open.");
  await app.keyboard.press("escape");
  await app.press("End the replay");
  await app.waitFor("1 of 1");
  await app.press("label:Close");
  await app.waitFor("Continue");
});
