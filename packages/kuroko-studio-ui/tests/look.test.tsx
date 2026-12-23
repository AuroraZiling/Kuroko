import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture } from "./game";

let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Look");
  await studio.app.waitFor("label:Noir");
});
afterEach(() => studio.end());

const theme = async () => JSON.parse(await studio.read("theme.json"));

test("a preset dresses the game", async () => {
  const { app } = studio;
  await app.press("label:Paper");
  await app.wait(200);
  expect((await theme()).preset).toBe("paper-novel");
  // Values of its own stay until they are dropped.
  expect((await theme()).tokens.accent).toBe("#f59e0b");
  await app.press("Drop my own values");
  await app.wait(200);
  expect((await theme()).tokens?.accent).toBe(undefined);
  await picture(app, "theme-paper");
});

test("a color is picked and taken back", async () => {
  const { app } = studio;
  await app.press("label:Accent: #f59e0b");
  await app.waitFor("label:Accent as text");
  await app.clear("label:Accent as text");
  await app.type("label:Accent as text", "#3366cc");
  await app.submit("label:Accent as text");
  await app.wait(500);
  await picture(app, "color");
  expect((await theme()).tokens.accent).toBe("#3366cc");
  await app.keyboard.press("Escape");
  await app.press("label:Back to the preset's >> nth=0");
  await app.wait(300);
  expect((await theme()).tokens.accent).toBe(undefined);
});

test("the font and the size of the text", async () => {
  const { app } = studio;
  await app.press("label:Font");
  await app.press("Serif");
  await app.wait(300);
  expect((await theme()).typography.font_family).toBe("serif");
  // The size comes after the font.
  const size = async () => (await theme()).typography.dialogue_font_size;
  for (let tab = 0; tab < 3 && (await size()) === 22; tab++) {
    await app.keyboard.press("tab");
    await app.keyboard.press("ArrowRight");
    await app.wait(300);
  }
  expect(await size()).toBe(23);
});

test("values on screen are named, added and moved", async () => {
  const { app } = studio;
  await app.press("On screen");
  await app.press("label:Corner");
  await app.waitFor("Bottom left");
  await app.press("Bottom left");
  await app.press("Add a value");
  await app.wait(300);
  await picture(app, "hud");
  const { hud } = await theme();
  expect(hud.position).toBe("bottom-left");
  expect(hud.items.length).toBe(2);
  await app.press("label:Take Rin away");
  await app.wait(200);
  expect((await theme()).hud.items.length).toBe(1);
  await app.press("label:Show them");
  await app.wait(200);
  expect((await theme()).hud.enabled).toBe(false);
});

test("the title of the game", async () => {
  const { app } = studio;
  await app.press("Share");
  await app.waitFor("label:Title of the game");
  await app.clear("label:Title of the game");
  await app.type("label:Title of the game", "The First Lamp");
  await app.submit("label:Title of the game");
  await app.wait(200);
  expect(JSON.parse(await studio.read("kuroko.json")).title).toBe("The First Lamp");
});
