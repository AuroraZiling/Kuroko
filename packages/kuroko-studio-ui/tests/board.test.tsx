import { afterEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, twice, until, windowed } from "./game";

let studio: Opened;
afterEach(() => studio.end());

const LETTERS = `---
id: ch03_letters
title: The Letters
---

## start | What the letters say

Morning.

@choice
- Open the first letter -> @jump #first
- Open the one with your name [if: read_letter] -> @jump #yours
- Leave them all -> @jump ch02_dusk#train

## first | The first letter

It is for the baker.

@jump #start

## yours | Yours

@if affection.rin > 3
@jump #together
@endif

Nothing more.

## together | Together

The end of the letters.

@ending letters "Every Letter Read"

## draft

A thought for later.

@jump #somewhere
`;

const card = (title: string) => `label:/^${title}, /`;
const KEPT = ".cache/flow-layout.json";

async function openBoard(options = {}) {
  studio = await openStudio({ reducedMotion: true, ...options });
  await studio.write("scenes/ch03_letters.scene.md", LETTERS);
  const { app } = studio;
  // So wide that the whole map fits as large as it is.
  await app.setViewport(1640, 920);
  await app.press("Story map");
  await app.waitFor(card("What the letters say"));
  return app;
}

test("the story map shows how the story branches", async () => {
  const app = await openBoard();
  await app.waitFor("3 endings");
  await app.wait(200);
  await picture(app, "board");
});

/** Where the first part was put; `null` when nothing was moved. */
async function put(): Promise<[number, number] | null> {
  const text = await studio.read(KEPT).catch(() => null);
  if (text === null) return null;
  return (JSON.parse(text) as { parts: { [part: string]: [number, number] } }).parts["ch01_post_office#start"]!;
}

test("a part is opened where it is written", async () => {
  const app = await openBoard();
  await app.press(card("Until It Goes Out"));
  // Chosen, and nothing else.
  expect(app.count("label:Scene")).toBe(0);
  // So long that the next press is not the second of a double click.
  await app.wait(600);
  await twice(app, card("Until It Goes Out"));
  await app.waitFor("label:Scene");
  await app.waitUntil(() => app.texts().includes("You'd miss it on purpose?"));
  // Back on the map, it is where the caret is.
  await app.press("Story map");
  await app.press(card("Yours"));
  await app.keyboard.press("Enter");
  await app.waitUntil(() => app.texts().includes("Nothing more."));
});

test("a part stays where it is put", async () => {
  const app = await openBoard();
  await app.drag(card("Closing Time"), { x: 40, y: -60 });
  await until(app, async () => (await put()) !== null);
  const [x, y] = (await put())!;
  expect(x).toBe(40);
  const nudge = (await windowed(app, "moving a part with the keys")) ? 8 : 0;
  if (nudge > 0) await app.keyboard.press("alt+ArrowDown");
  await until(app, async () => (await put())![1] === y + nudge);
  await app.wait(300);
  await picture(app, "board-moved");
  await app.press("label:Arrange again");
  await until(app, async () => (await put()) === null);
  await app.press("Put it back");
  await until(app, async () => (await put()) !== null);
  expect(await put()).toEqual([x, y + nudge]);
});

test("the keys lead around the story map", async () => {
  const app = await openBoard();
  if (await windowed(app, "the arrow keys")) {
    await app.press(card("Closing Time"));
    await app.keyboard.press("ArrowRight");
    await app.keyboard.press("ArrowRight");
    await app.keyboard.press("Enter");
    await app.waitUntil(() => app.texts().includes("Outside, the wind has the hill to itself."));
    await app.press("Story map");
  }
  await app.press("label:Zoom out");
  await app.waitFor("80%");
  await app.keyboard.press("0");
  await app.waitUntil(() => !app.texts().includes("80%"));
  await app.press("label:Zoom in");
  await app.press("label:Zoom in");
  await app.wait(300);
  await picture(app, "board-near");
  await app.press("label:Show the whole story");
  await app.wait(300);
  await picture(app, "board-whole");
  // From one part with a problem to the next.
  await app.press("5 parts to look at");
  await app.keyboard.press("Enter");
  await app.waitUntil(() => app.texts().some((line) => line.includes("Morning.")));
});

test("the wheel moves the story map, and zooms with Ctrl", async () => {
  const app = await openBoard();
  if (await windowed(app, "the wheel")) return;
  await app.waitFor("100%");
  await app.wheel("id:flow", { y: 240 });
  await app.waitFor("100%");
  await app.keyboard.down("ctrl");
  await app.wheel("id:flow", { y: 240 });
  await app.keyboard.up("ctrl");
  await app.waitUntil(() => !app.texts().includes("100%"));
});

test("what the reader chooses leads to its line", async () => {
  const app = await openBoard({ colorScheme: "dark" });
  await app.press("label:/^Open the one with your name, if read_letter/");
  // So long that the next press is not the second of a double click.
  await app.wait(600);
  await picture(app, "board-dark");
  await twice(app, "label:/^Open the one with your name/");
  await app.waitFor("label:Scene");
  await app.waitUntil(() => app.texts().includes("Morning."));
});
