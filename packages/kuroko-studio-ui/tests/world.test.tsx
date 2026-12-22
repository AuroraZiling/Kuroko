import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, STARTER } from "./game";

let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Bible and cast");
  await studio.app.waitFor("label:New character");
});
afterEach(() => studio.end());

test("a character is made with an expression, described and drawn", async () => {
  const { app } = studio;
  await app.press("label:New character");
  await app.type("role:dialog >> label:Name", "Mio");
  await app.screenshot(".nsh/shots/new-character.png");
  await app.press("Create");
  await app.waitUntil(() => app.texts().includes("3 characters"));
  expect(await studio.read("characters/mio.yaml")).toContain('name: "Mio"');

  await app.press("label:Add an expression");
  await app.type("role:dialog >> label:Name", "smile");
  await app.press("Add");
  await app.waitFor("label:smile, to draw");
  await app.press("label:smile, to draw");
  await app.clear("label:Description");
  await app.type("label:Description", "A crooked grin");
  await app.press("Describe");
  await app.waitUntil(() => app.texts().includes("A crooked grin"));
  expect(await studio.read("characters/mio.yaml")).toContain("A crooked grin");

  await app.dropFiles("label:smile, to draw", [`file:///${STARTER}/assets/bg/hill.png`]);
  await app.waitFor("label:smile, drawn");
  await app.screenshot(".nsh/shots/expressions.png");
});

test("the menu of an expression takes it away", async () => {
  const { app } = studio;
  await app.press("Rin");
  await app.waitFor("label:shy, to draw");
  await app.press("label:What to do with shy");
  await app.screenshot(".nsh/shots/expression-menu.png");
  await app.press("Remove");
  await app.waitUntil(() => !app.shows("label:shy, to draw"));
  expect((await studio.read("characters/rin.yaml")).includes("shy")).toBe(false);
});

test("the scale and the facing of a character are set", async () => {
  const { app } = studio;
  await app.press("Rin");
  await app.press("Left");
  await app.wait(300);
  expect(await studio.read("characters/rin.yaml")).toContain('facing: "left"');
});

test("a page of the lorebook is written and read", async () => {
  const { app } = studio;
  await app.press("label:New page");
  await app.type("label:Title", "The post office");
  await app.press("Create");
  await app.waitFor("label:Page");
  await app.type("label:Page", "\nIt has **one** lamp.");
  await app.waitUntil(() => app.texts().some((line) => line.includes("It has one lamp.")));
  await app.screenshot(".nsh/shots/lore.png");
  await app.press("Read");
  await app.press("Write");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  // Below the title, where the caret of a new page is.
  expect(await studio.read("world/the_post_office.md")).toContain("# The post office\n\nIt has **one** lamp.");
});

test("a variable is made, sorted and removed", async () => {
  const { app } = studio;
  await app.press("Variables");
  await app.waitFor("label:Variables");
  await app.press("New variable");
  await app.type("label:Name", "letters");
  await app.press("Create");
  await app.waitUntil(() => app.texts().includes("letters"));
  expect(JSON.parse(await studio.read("kuroko.json")).variables.letters).toEqual({ type: "int", default: 0 });
  await app.press("text:Name");
  await app.screenshot(".nsh/shots/variables.png");
  await app.press("text:letters");
  await app.press("label:Remove this variable");
  await app.waitUntil(() => !app.texts().includes("letters"));
});
