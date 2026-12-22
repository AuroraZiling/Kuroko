import { type AccessibilityNode, afterEach, beforeEach, expect, test } from "nsh/test";

import { mkdir, writeFile } from "fs/promises";
import { Buffer } from "buffer";

import { type Opened, openStudio, picture, STARTER } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const PICTURE = `file:///${STARTER}/assets/bg/hill.png`;
/** A red picture. */
const RED = "iVBORw0KGgoAAAANSUhEUgAAABAAAAAJCAIAAAC0SDtlAAAAFElEQVR4nGM4IadBEmIY1TAoNAAAM9aX4RWRF80AAAAASUVORK5CYII=";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Stage and script");
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** What the stage says. */
const said = () => {
  const words = (node: AccessibilityNode): string => `${node.name} ${node.children.map(words).join(" ")}`;
  const stage = studio.app.accessibility("id:stage");
  return stage === null ? "" : words(stage);
};

/** The script on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

test("a picture dropped on a missing one takes its place", async () => {
  const { app } = studio;
  const described = "id:stage >> Small hilltop post office, late afternoon light through tall windows, half-packed crates";
  await app.waitFor(described);
  await app.dropFiles("label:post_office, still to be made", [PICTURE]);
  await app.waitFor("label:post_office, write into the script");
  // On the stage as well, and again when somebody draws it anew.
  await app.waitUntil(() => !app.shows(described));
  await app.wait(400);
  await picture(app, "dropped");
  await writeFile(`${studio.folder}/assets/bg/post_office.png`, Buffer.from(RED, "base64"));
  await app.wait(1500);
  await picture(app, "redrawn");
});

test("what is missing leads to its line", async () => {
  const { app } = studio;
  await app.press("label:Problems and unresolved assets");
  await app.press("Unresolved assets");
  await app.waitFor("label:Unresolved assets");
  await picture(app, "unresolved");
  await app.press("label:cg last_train, used 1 times");
  // The caret is there, and the stage with it: at the line the picture is shown for.
  await app.waitUntil(() => said().includes("The carriage shrinks to one lit window"));
  await picture(app, "unresolved-gone");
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
  for (let step = 0; step < 20 && !said().includes("Read it together"); step++) {
    await app.press("label:Back one line");
    await app.wait(80);
  }
  await app.waitFor("id:stage >> label:Read it together");
  await picture(app, "choice");
  // The window's keys are the Studio's.
  await app.keyboard.press("1");
  await app.wait(400);
  expect(said()).toContain("Read it together");
  await app.press("id:stage >> label:Read it together");
  await app.waitUntil(() => !said().includes("Read it together"));
});

test("panels stay where they are put", async () => {
  const { app } = studio;
  await app.dragAndHold("text:Details", { x: 0, y: -260 });
  await app.wait(200);
  await picture(app, "dock-drag");
  await app.drop();
  await app.wait(300);
  await picture(app, "docked");
  const kept = JSON.parse(app.storage().studio as string) as { layouts: { script?: unknown } };
  expect(JSON.stringify(kept.layouts.script)).toContain("inspector");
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
  // Beside the stage, the menu of a picture has no room but over it.
  const tab = app.layout("text:Assets")!;
  await app.dragAndHold("text:Assets", { x: stage.x + 30 - tab.x, y: stage.y + stage.height / 2 - tab.y });
  await app.drop();
  await app.wait(400);
  await app.rightClick("text:platform");
  await app.wait(300);
  await picture(app, "above-menu");
  const menu = app.layout("text:Show where it is used")!;
  const beside = app.layout("id:stage")!;
  expect(menu.x + menu.width > beside.x && menu.y < beside.y + beside.height).toBe(true);
});

test("a problem in a translation says where it is", async () => {
  const { app, folder } = studio;
  await mkdir(`${folder}/locales`, { recursive: true });
  await writeFile(`${folder}/locales/ja.json`, "{");
  await app.press("label:Problems and unresolved assets");
  await app.waitFor("text:KRK-E001", { timeout: 15000 });
  await app.press("text:KRK-E001");
  await app.waitFor("Translations are edited outside Studio");
});
