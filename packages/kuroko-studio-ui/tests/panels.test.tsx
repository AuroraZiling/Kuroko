import { afterEach, beforeEach, expect, test } from "nsh/test";

import { mkdir, writeFile } from "fs/promises";
import { Buffer } from "buffer";

import { openBible, type Opened, openStudio, picture, said, STARTER, until } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const PICTURE = `file:///${STARTER}/assets/bg/hill.png`;
/** A red picture. */
const RED = "iVBORw0KGgoAAAANSUhEUgAAABAAAAAJCAIAAAC0SDtlAAAAFElEQVR4nGM4IadBEmIY1TAoNAAAM9aX4RWRF80AAAAASUVORK5CYII=";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** The script on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

test("a picture dropped on a missing one takes its place", async () => {
  const { app } = studio;
  const described = "id:stage >> Small hilltop post office, late afternoon light through tall windows, half-packed crates";
  await app.waitFor("id:stage");
  // In a window the graphics card draws these words, and nobody can ask for them.
  if (!(await picture(app, "to-draw"))) await app.waitFor(described);
  await app.press("Assets");
  await app.dropFiles("label:/^post office, still to be made/", [PICTURE]);
  await app.waitFor("label:post office, on the stage");
  // On the stage as well, and again when somebody draws it anew.
  await app.waitUntil(() => !app.shows(described));
  await app.wait(400);
  await picture(app, "dropped");
  await writeFile(`${studio.folder}/assets/bg/post_office.png`, Buffer.from(RED, "base64"));
  await until(app, () => app.shows("label:post office, on the stage"));
  await picture(app, "redrawn");
});

test("what is missing leads to its line", async () => {
  const { app } = studio;
  await openBible(app, "Cast");
  // It takes no room before it is asked for, and none after.
  expect(app.shows("label:What to look at")).toBe(false);
  const missing = "label:11 missing assets";
  await app.press(missing);
  await app.waitFor("label:What to look at");
  await app.press(missing);
  await app.waitUntil(() => !app.shows("label:What to look at"));
  await app.press(missing);
  await picture(app, "missing");
  await app.press("label:Event picture last_train, used once");
  // The caret is there, and the stage with it: at the line the picture is shown for.
  await app.waitUntil(() => said(studio.app).includes("The carriage shrinks to one lit window"));
  await app.waitFor("label:Scene");
  await picture(app, "missing-gone");
});

test("a name is completed in the source", async () => {
  const { app } = studio;
  await app.press("Source");
  await app.waitFor("label:Script");
  await app.press("text:Source");
  await app.type("label:Script", "");
  await app.keyboard.press("mod+end");
  await app.keyboard.press("Enter");
  await app.type("label:Script", "@show ");
  await app.wait(500);
  await picture(app, "completion0");
  await app.type("label:Script", "h");
  await app.wait(500);
  await picture(app, "completion1");
  await app.type("label:Script", "a");
  await app.wait(500);
  await picture(app, "completion");
  await app.keyboard.press("Enter");
  await app.wait(200);
  expect(/\n@show haru\S*\n*$/.test(await saved())).toBe(true);
});

test("a choice is made on the stage", async () => {
  const { app } = studio;
  await app.press("text:Some Things Stay Sealed >> nth=0");
  await app.wait(300);
  await app.press("text:To Whoever Stays Last >> nth=0");
  for (let step = 0; step < 20 && !said(studio.app).includes("Read it together"); step++) {
    await app.press("label:Back one line");
    await app.wait(80);
  }
  await app.waitFor("id:stage >> label:Read it together");
  await picture(app, "choice");
  // The window's keys are the Studio's.
  await app.keyboard.press("1");
  await app.wait(400);
  expect(said(studio.app)).toContain("Read it together");
  await app.press("id:stage >> label:Read it together");
  await app.waitUntil(() => !said(studio.app).includes("Read it together"));
});

test("the panes keep the size they are given, and stay hidden", async () => {
  const { app } = studio;
  const kept = () =>
    JSON.parse(app.storage().studio as string) as { sizes: { stage?: number }; stage: boolean; drawer: boolean };
  const before = app.layout("id:stage")!.width;
  // The first edge is the drawer's.
  await app.drag("label:Resize the panes >> nth=1", { x: 120, y: 0 });
  await app.wait(300);
  const narrow = app.layout("id:stage")!.width;
  expect(Math.abs(before - 120 - narrow) < 4).toBe(true);
  await picture(app, "narrow-stage");
  // It is as narrow when it comes back, without the drawer as well.
  await app.keyboard.press("mod+shift+b");
  await app.waitUntil(() => !app.shows("id:stage"));
  await app.wait(200);
  await picture(app, "no-stage");
  await app.press("label:Show the stage");
  await app.waitFor("id:stage");
  await app.wait(200);
  expect(Math.abs(app.layout("id:stage")!.width - narrow) < 4).toBe(true);
  await app.press("label:Hide the drawer");
  await app.waitUntil(() => !app.shows("New scene"));
  expect(kept().drawer).toBe(false);
  expect(kept().stage).toBe(true);
  expect(Math.abs((kept().sizes.stage ?? 0) - narrow) < 80).toBe(true);
  await app.press("label:Show the drawer");
  await app.waitFor("New scene");
  expect(kept().drawer).toBe(true);
});

test("menus and tooltips open above the stage", async () => {
  const { app } = studio;
  const stage = app.layout("id:stage")!;
  await app.hover("label:On to the next line");
  await app.waitFor("text:On to the next line");
  await app.wait(200);
  await picture(app, "above-tooltip");
  const tip = app.layout("text:On to the next line")!;
  expect(tip.y < stage.y + stage.height).toBe(true);
  // The menus of the bar have no room but over it.
  await app.press("label:Ways to play");
  await app.wait(300);
  await picture(app, "above-menu");
  const menu = app.layout("label:In a window of its own, from the title")!;
  expect(menu.x + menu.width > stage.x && menu.y + menu.height > stage.y).toBe(true);
});

test("a problem in a translation says where it is", async () => {
  const { app, folder } = studio;
  await mkdir(`${folder}/locales`, { recursive: true });
  await writeFile(`${folder}/locales/ja.json`, "{");
  await app.waitFor("label:1 problem", { timeout: 15000 });
  await app.press("label:1 problem");
  await app.waitFor("text:KRK-E001");
  await app.press("text:KRK-E001");
  // Nothing can be typed there: it would be written over what is in the file.
  await app.waitFor("locales/ja.json cannot be read");
  await writeFile(`${folder}/locales/ja.json`, `{ "schema_version": 1, "language": "ja" }`);
  await app.waitFor("label:Texts in 日本語", { timeout: 15000 });
  expect(app.texts().includes("locales/ja.json cannot be read")).toBe(false);
});
