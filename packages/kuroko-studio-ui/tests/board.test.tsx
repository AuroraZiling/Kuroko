import { mkdir, readFile, writeFile } from "fs/promises";
import { type App, afterEach, expect, test } from "nsh/test";

import { BAND, type Opened, openBand, openStudio, picture, STARTER, twice, until, windowed } from "./game";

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

/** The map of the starter game; with `letters`, of one with parts that something is wrong with. */
async function openBoard({ letters = false, ...options }: { letters?: boolean; colorScheme?: "light" | "dark" } = {}): Promise<App> {
  studio = await openStudio({ reducedMotion: true, ...options });
  if (letters) await studio.write("scenes/ch03_letters.scene.md", LETTERS);
  const { app } = studio;
  // So large that the whole map fits as large as it is: what is showing is told without the zoom.
  await app.setViewport(1640, letters ? 1500 : 920);
  await app.press("Story Map");
  await app.waitFor(card(letters ? "What the letters say" : "The Seven O'Clock"));
  return app;
}

const POST_OFFICE = "Small hilltop post office, late afternoon light through tall windows, half-packed crates";
const count = (app: App, text: string) => app.texts().filter((shown) => shown === text).length;

test("a part is shown with its background and how it begins", async () => {
  const app = await openBoard();
  await app.waitFor("Endings 2");
  // Still to be drawn: what it will show. Two parts begin with what the part before left there.
  await app.waitUntil(() => count(app, POST_OFFICE) === 3);
  expect(app.shows("Country railway platform at night, a single carriage with its windows lit, light rain")).toBe(true);
  // Who says it, and what they say.
  expect(app.shows("Rin  You'd miss it on purpose?")).toBe(true);
  expect(app.shows("Outside, the wind has the hill to itself.")).toBe(true);
  expect(app.count("label:/^Until It Goes Out, .*, begins: Rin: You'd miss it on purpose\\?$/")).toBe(1);
  await app.wait(200);
  await picture(app, "board");

  // Drawn by now.
  await mkdir(`${studio.folder}/assets/bg`, { recursive: true });
  await writeFile(`${studio.folder}/assets/bg/post_office.png`, await readFile(`${STARTER}/assets/bg/title.png`));
  await app.waitUntil(() => count(app, POST_OFFICE) === 0);
  // The scene goes on somewhere else.
  const script = await studio.read("scenes/ch01_post_office.scene.md");
  await studio.write("scenes/ch01_post_office.scene.md", script.replace("@se paper\n@mode nvl", '@bg attic "The attic"\n@mode nvl').replace("Dear whoever stays last,", "To you,"));
  await app.waitFor("The attic");
  await app.waitFor("To you,");
  await app.wait(300);
  await picture(app, "board-drawn");
});

test("from afar, a part is told by its picture and its title", async () => {
  const app = await openBoard();
  await app.waitFor("100%");
  await app.waitFor("Read it together");
  await app.press("label:Zoom out");
  await app.waitFor("80%");
  expect(app.shows("Rin  You'd miss it on purpose?")).toBe(true);
  await app.press("label:Zoom out");
  await app.waitFor("64%");
  await app.waitUntil(() => !app.shows("Rin  You'd miss it on purpose?"));
  expect(app.shows("Read it together")).toBe(false);
  expect(app.shows("Until It Goes Out")).toBe(true);
  // Whoever hears it is told the same.
  expect(app.count("label:/^Until It Goes Out, .*, begins: Rin: You'd miss it on purpose\\?$/")).toBe(1);
});

test("the story map shows how the story branches", async () => {
  const app = await openBoard({ letters: true });
  await app.waitFor("Endings 3");
  await app.wait(200);
  await picture(app, "board-letters");
  await app.press("label:Zoom in");
  await app.waitFor("Nothing leads here");
  await app.waitFor("#somewhere is missing");
  await app.waitFor("No background yet");
  await app.wait(200);
  await picture(app, "board-letters-near");
});

test("the game is played from a part", async () => {
  const app = await openBoard();
  await app.rightClick(card("Until It Goes Out"));
  await app.press("Play from here");
  await app.waitFor("id:player");
  await app.waitFor("label:/You'd miss it on purpose/", { timeout: 10000 });
});

/** Where the first part was put; `null` when nothing was moved. */
async function put(): Promise<[number, number] | null> {
  const text = await studio.read(KEPT).catch(() => null);
  if (text === null) return null;
  return (JSON.parse(text) as { parts: { [part: string]: [number, number] } }).parts["ch01_post_office#start"]!;
}

test("a part is opened where it is written", async () => {
  const app = await openBoard({ letters: true });
  await app.press(card("Until It Goes Out"));
  // Chosen: its way is told, and the script stays behind.
  await app.waitFor("id:route");
  expect(app.count("label:Scene")).toBe(0);
  // So long that the next press is not the second of a double click.
  await app.wait(600);
  await twice(app, card("Until It Goes Out"));
  await app.waitFor("label:Scene");
  await app.waitUntil(() => app.texts().includes("You'd miss it on purpose?"));
  // Back on the map, it is where the caret is.
  await app.press("Story Map");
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
  const app = await openBoard({ letters: true });
  if (await windowed(app, "the arrow keys")) {
    await app.press(card("Closing Time"));
    await app.keyboard.press("ArrowRight");
    await app.keyboard.press("ArrowRight");
    await app.keyboard.press("Enter");
    await app.waitUntil(() => app.texts().includes("Outside, the wind has the hill to itself."));
    await app.press("Story Map");
  }
  const level = () => app.texts().find((shown) => shown.endsWith("%"));
  const whole = level();
  await app.press("label:Zoom out");
  await app.waitUntil(() => level() !== whole);
  await app.keyboard.press("0");
  await app.waitUntil(() => level() === whole);
  await app.press("label:Zoom in");
  await app.press("label:Zoom in");
  await app.wait(300);
  await picture(app, "board-near");
  await app.press("label:Show the whole story");
  await app.wait(300);
  await picture(app, "board-whole");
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
  const app = await openBoard({ letters: true, colorScheme: "dark" });
  await app.press("label:Zoom in");
  await app.press("label:/^Open the one with your name, if read_letter/");
  // So long that the next press is not the second of a double click.
  await app.wait(600);
  await picture(app, "board-dark");
  await twice(app, "label:/^Open the one with your name/ >> nth=0");
  await app.waitFor("label:Scene");
  await app.waitUntil(() => app.texts().includes("Morning."));
});

test("a choice is found and followed from afar, and the script stays where it is", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  await app.setViewport(1480, 920);
  const caret = () => app.texts().find((text) => text.startsWith("night1 ·"));
  await app.waitUntil(() => caret() !== undefined);
  const before = caret();
  await app.press("Story Map");
  await app.waitFor("45%");
  // The part the caret is in is marked, and nothing is told of it.
  expect(app.shows("id:route")).toBe(false);
  await app.type("label:Find a part", "ship channel");
  await app.waitFor("1 part");
  await app.keyboard.press("Enter");
  await app.waitFor("1 of 1");
  const told = (text: string) => `id:route >> ${/^(text|label):/.test(text) ? text : `text:${text}`}`;
  await app.waitFor(told("One Night Left"));
  for (const words of [
    "Climb the mast with Sena, and see the eleven harbors",
    "if trust.sena is at least 3",
    "Keep the ship channel open until the last boat is in",
    "route: iwao",
    "Go past the end of the dial, and stay there",
    "if pages is not 0",
    "Go home early. It is over anyway",
    "Dead Air",
  ]) {
    await app.waitFor(told(words));
  }
  // No line has its words yet, and none came nearer.
  expect(app.shows("45%")).toBe(true);
  await picture(app, "board-route");
  // On to where it ends.
  await app.press(told("label:/^4, Go home early/"));
  await app.waitFor(told("Ending: Dead Air"));
  await app.press(told("label:/^from One Night Left, /"));
  await app.waitFor(told("Go home early. It is over anyway"));
  await app.press("label:Close");
  await app.waitUntil(() => !app.shows("id:route"));
  await app.press("Write");
  await app.waitFor("label:Scene");
  expect(caret()).toBe(before);
});

test("parts of a kind are gone through", async () => {
  const app = await openBoard({ letters: true });
  await app.press("text:/^Broken 1/");
  await app.waitFor("1 part");
  await app.press("label:The next one");
  await app.waitFor("id:route >> #somewhere is missing");
  await app.press("text:/^Not reached/");
  await app.waitFor("text:/^\\d part/");
  await app.press("text:/^Endings 3/");
  await app.waitFor("3 parts");
  await app.press("label:The one before");
  await app.waitFor("3 of 3");
  await app.press("label:The next one");
  await app.waitFor("1 of 3");
  await picture(app, "board-endings");
  await app.type("label:Find a part", "nowhere at all");
  await app.waitFor("none");
  await app.clear("label:Find a part");
  await app.press("text:/^All/");
  await app.waitUntil(() => !app.shows("label:The next one"));
});

test("a scene is one card, and its parts are back where they were", async () => {
  const app = await openBoard();
  await app.drag(card("Closing Time"), { x: 40, y: -60 });
  await until(app, async () => (await put()) !== null);
  const kept = await studio.read(KEPT);
  await app.rightClick(card("Closing Time"));
  await app.press("text:Show this scene as one card");
  await app.waitUntil(() => !app.shows(card("Closing Time")));
  const scene = card("The Last Day of the Post Office");
  await app.waitFor(scene);
  await app.waitFor("id:route");
  await picture(app, "board-folded");
  await app.press("label:Show each scene as one card");
  await app.waitFor("All 2");
  await app.press("label:Show every part");
  await app.waitFor(card("Closing Time"));
  expect(await studio.read(KEPT)).toBe(kept);
});

test("the map comes back to the caret where that moved, and else to what was looked at", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app, read } = studio;
  await app.setViewport(1480, 920);
  const caret = () => app.texts().find((text) => /^night\d ·/.test(text));
  await app.waitUntil(() => caret() !== undefined);
  await app.press("Story Map");
  await app.waitFor("45%");
  const [first, third] = ["Four Nights Left", "One Night Left"];
  /** The cards that are marked. Where one is cannot be asked: what is laid out knows nothing of the zoom. */
  const marked = (node = app.accessibility()!): string[] => [
    ...(node.selected && /, leads to /.test(node.name) ? [node.name.split(",")[0]!] : []),
    ...node.children.flatMap((child) => marked(child)),
  ];
  const drawn = await picture(app, "board-caret");
  /** Presses another card than the one that is told of. In a window none can be found that only the zoom brings into view. */
  const another = async () => {
    if (!drawn) await app.press(card("How It Is Done"));
    await app.wait(100);
  };
  const away = async (then?: () => Promise<void>) => {
    await app.press("Write");
    await app.waitFor("label:Scene");
    await then?.();
    await app.wait(300);
    await app.press("Story Map");
    await app.wait(300);
  };
  await app.type("label:Find a part", "ship channel");
  await app.waitFor("1 part");
  await app.keyboard.press("Enter");
  await app.waitFor("id:route >> text:One Night Left");
  const begun = caret();

  // Nothing moved: it is as it was left.
  await away();
  expect(app.shows("id:route >> text:One Night Left")).toBe(true);
  expect(marked()).toEqual([third]);
  expect(caret()).toBe(begun);

  // Whoever goes away before a press counts has not chosen anything.
  const way = "id:route >> label:/^4, Go home early/";
  expect(app.shows(way)).toBe(true);
  await another();
  await away();
  expect(app.shows("id:route >> text:One Night Left")).toBe(true);
  expect(app.shows(way)).toBe(true);
  expect(marked()).toEqual([third]);

  // The caret went on, also within the part it was in: the map shows where, and tells of nothing.
  await away(() => app.press("text:/^The last bus leaves you/"));
  expect(caret()).toBe("night1 · #start · Beat 2");
  expect(app.shows("id:route")).toBe(false);
  expect(marked()).toEqual([first]);
  await picture(app, "board-return");
  expect(app.shows("45%")).toBe(true);
  expect(app.value("label:Find a part")).toBe("ship channel");

  // Found again, and left in the middle of a press with the caret on another line.
  await app.press("label:The next one");
  await app.waitFor("id:route >> text:One Night Left");
  await another();
  await away(() => app.press("text:/^Above the roofs there is a hill/"));
  expect(app.shows("id:route")).toBe(false);
  expect(marked()).toEqual([first]);
  expect(await read("scenes/night1.scene.md")).toBe(await readFile(`${BAND}/scenes/night1.scene.md`, "utf8").then((text) => text.replaceAll("\r\n", "\n")));
});

test("where a part was put by hand stays, whatever is looked for", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app, read } = studio;
  await app.press("Story Map");
  await app.waitFor("45%");
  await app.drag(card("Four Nights Left"), { x: 40, y: 30 });
  await until(app, async () => (await read(KEPT).catch(() => "")).includes("night1#start"));
  const kept = await read(KEPT);
  await app.type("label:Find a part", "ship channel");
  await app.keyboard.press("Enter");
  await app.waitFor("id:route");
  await app.press("Write");
  await app.press("text:/^The last bus leaves you/");
  await app.press("Story Map");
  await app.wait(300);
  expect(await read(KEPT)).toBe(kept);
});
