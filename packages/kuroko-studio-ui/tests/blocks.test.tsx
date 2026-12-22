import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const FIRST = "The post office on Lantern Hill closes today. Not for the night. For good.";
const LETTER = "A single envelope. No stamp, no sender. The address is one line, in brown ink: {color=#fcd34d}To whoever stays last.{/color}";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Stage and script");
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** The blocks of the script on disk, everything saved. */
async function blocks() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return (await studio.read(FILE)).split("\n").filter((line) => line !== "");
}

test("the handle of a block moves, copies and removes it", async () => {
  const { app } = studio;
  await app.hover(`text:${FIRST}`);
  await app.waitFor("label:Block");
  await app.press("label:Block");
  await app.waitFor("Copy below");
  await app.screenshot(".nsh/shots/block-menu.png");
  await app.press("Copy below");
  expect((await blocks()).filter((line) => line === FIRST).length).toBe(2);
  await app.hover(`text:${FIRST} >> nth=0`);
  await app.press("label:Block");
  await app.press("Remove");
  const once = await blocks();
  expect(once.filter((line) => line === FIRST).length).toBe(1);
  await app.hover(`text:${FIRST}`);
  await app.press("label:Block");
  await app.press("Move up");
  const moved = await blocks();
  expect(moved.indexOf(FIRST)).toBe(once.indexOf(FIRST) - 1);
  // And back, as every edit.
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("mod+z");
  expect((await blocks()).join("\n")).toBe(once.join("\n"));
});

test("a block is dragged to another place", async () => {
  const { app } = studio;
  const before = await blocks();
  await app.hover(`text:${FIRST}`);
  await app.waitFor("label:Block");
  await app.dragAndHold("label:Block", { x: 60, y: -78 });
  await app.wait(150);
  await app.screenshot(".nsh/shots/block-drag.png");
  await app.drop();
  await app.wait(200);
  const after = await blocks();
  expect(after.indexOf(FIRST) < before.indexOf(FIRST)).toBe(true);
  expect(after.toSorted().join("\n")).toBe(before.toSorted().join("\n"));
});

test("words are made to shake from the bar over them", async () => {
  const { app } = studio;
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("End");
  await app.keyboard.press("shift+ctrl+left");
  await app.keyboard.press("shift+ctrl+left");
  await app.waitFor("label:Shake");
  await app.screenshot(".nsh/shots/mark-bar.png");
  await app.press("label:Shake");
  await app.wait(300);
  expect((await blocks()).some((line) => line.startsWith("The post office") && /\{shake\}.+\{\/shake\}/.test(line))).toBe(true);
  // What was not touched is as it was.
  expect((await blocks()).includes(LETTER)).toBe(true);
});
