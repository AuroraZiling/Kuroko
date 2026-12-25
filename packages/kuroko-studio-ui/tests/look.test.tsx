import { lstat, mkdir, readFile, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, pause, picture, PICTURES, until } from "./game";

let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Look");
  await studio.app.waitFor("label:Noir");
});
afterEach(() => studio.end());

const theme = async () => JSON.parse(await studio.read("theme.json"));
const there = (file: string) => lstat(`${studio.folder}/${file}`).then(() => true, () => false);
const size = async (file: string) => (await lstat(`${studio.folder}/${file}`)).size;

test("a preset dresses the game", async () => {
  const { app } = studio;
  await app.press("label:Paper");
  await app.wait(200);
  expect((await theme()).preset).toBe("paper-novel");
  expect(app.accessibility("label:Paper")!.checked).toBe("true");
  // Values of its own stay until they are dropped, and come back as they were.
  expect((await theme()).tokens.accent).toBe("#f59e0b");
  await app.waitFor("Your own, whichever you take: accent, nameplate.");
  await app.press("Use the preset's");
  await app.wait(200);
  expect((await theme()).tokens?.accent).toBe(undefined);
  expect(app.shows("Use the preset's")).toBe(false);
  await picture(app, "theme-paper");
  await app.press("Put mine back");
  await app.wait(200);
  expect((await theme()).tokens.accent).toBe("#f59e0b");
  // The presets are one stop of the keyboard, and the arrow keys lead from one to the next.
  // Without a window only a list gives the focus back, and the first one is a good way below.
  await app.press("label:Font");
  await app.press("role:option[Serif]");
  for (let tab = 0; tab < 40 && (await theme()).preset === "paper-novel"; tab++) {
    await app.keyboard.press("shift+tab");
    await app.keyboard.press("ArrowRight");
    await app.wait(50);
  }
  expect((await theme()).preset).toBe("cyber-neon");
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
  await app.press("label:Accent: as the preset has it");
  await app.wait(300);
  expect((await theme()).tokens.accent).toBe(undefined);
});

test("a color that still moves is taken back, and does not come again", async () => {
  const { app } = studio;
  const before = await studio.read("theme.json");
  await app.press("label:Accent: #f59e0b");
  await app.waitFor("label:Accent as text");
  await app.drag("label:Hue", { x: 60, y: 0 });
  expect(await studio.read("theme.json")).toBe(before);
  await app.keyboard.press("mod+z");
  expect(await studio.read("theme.json")).toBe(before);
  await app.wait(500);
  expect(await studio.read("theme.json")).toBe(before);
  await app.waitFor("label:Accent: #f59e0b");
  await app.keyboard.press("mod+shift+z");
  expect((await theme()).tokens.accent).not.toBe("#f59e0b");
});

test("the colors of the cast are at hand, and bad ones are told", async () => {
  const { app } = studio;
  expect(app.shows("role:alert")).toBe(false);
  await app.press("label:/^Dialogue text: /");
  await app.waitFor("In this game");
  await app.press("label:Rin: #f472b6");
  await app.wait(300);
  expect((await theme()).tokens.dialogue_text).toBe("#f472b6");
  await app.clear("label:Dialogue text as text");
  await app.type("label:Dialogue text as text", "#222222");
  await app.submit("label:Dialogue text as text");
  await app.waitFor("text:/hard to read on this box/");
  await picture(app, "hard-to-read");
});

test("the title screen has a picture of its own", async () => {
  const { app } = studio;
  const file = "assets/bg/title.png";
  const [title, hill] = [await size(file), await size("assets/bg/hill.png")];
  await app.press("Title screen");
  await app.waitFor("label:Title screen: The Last Lamp on Lantern Hill");
  await app.press("Take it away");
  await until(app, async () => !(await there(file)));
  await app.waitFor("Choose a picture…");
  await app.press("Put it back");
  await until(app, () => there(file));
  expect(await size(file)).toBe(title);
  await app.waitFor("Choose another…");
  // One that is in the game already is copied: the scenes keep theirs.
  await app.press("label:hill as the title picture");
  await until(app, async () => (await size(file)) === hill);
  expect(await there("assets/bg/hill.png")).toBe(true);
  await app.clear("label:Title");
  await app.type("label:Title", "The First Lamp");
  await app.submit("label:Title");
  await app.waitFor("label:Title screen: The First Lamp");
  await picture(app, "title-screen");
  // Past the copies and the two buttons the keyboard is at the tabs: nothing on the picture is a stop.
  await app.type("label:Title", "");
  for (const _ of ["hill", "Take it away", "Choose another…", "the tabs"]) await app.keyboard.press("shift+tab");
  await app.keyboard.press("ArrowLeft");
  await app.waitFor("Preset");
});

test("the font and the size of the text", async () => {
  const { app } = studio;
  await app.press("label:Font");
  await app.press("role:option[Serif]");
  await app.wait(300);
  expect((await theme()).typography.font_family).toBe("serif");
  // The size comes after the fonts.
  const size = async () => (await theme()).typography.dialogue_font_size;
  for (let tab = 0; tab < 6 && (await size()) === 22; tab++) {
    await app.keyboard.press("tab");
    await app.keyboard.press("ArrowRight");
    await app.wait(300);
  }
  expect(await size()).toBe(23);
});

test("words stand on the picture itself, with an edge", async () => {
  const { app } = studio;
  await app.drag("label:Text outline", { x: 60, y: 0 });
  await app.waitFor("label:Color of the outline: #14141b");
  const { width, color } = (await theme()).typography.outline;
  expect(width).toBeGreaterThan(0);
  expect(color).toBe("#14141b");
  await app.press("Around");
  await app.waitFor("label:Softness of the shadow");
  expect((await theme()).typography.glow).toEqual({ color: "#14141b", blur: 8 });
  // There is one or the other, and the color stays.
  await app.press("Below");
  await app.waitUntil(() => studio.app.accessibility("role:tab[Below]")!.selected === true);
  const { shadow, glow } = (await theme()).typography;
  expect(shadow).toEqual({ color: "#14141b", x: 0, y: 2, blur: 6 });
  expect(glow).toBe(undefined);
  await app.waitFor("Your own, whichever you take: accent, nameplate, text outline, shadow.");
  await picture(app, "edges");
  await app.press("None");
  await app.waitUntil(() => !app.shows("label:Softness of the shadow"));
  expect((await theme()).typography.shadow).toBe(undefined);
});

test("players get fonts to choose from, and the menus sounds", async () => {
  const { app } = studio;
  await app.press("role:switch[Serif]");
  await app.press("role:switch[Monospace]");
  await app.wait(200);
  expect((await theme()).typography.reader_fonts).toEqual(["serif", "mono"]);
  await app.press("role:switch[Serif]");
  await app.press("role:switch[Monospace]");
  await app.wait(200);
  expect((await theme()).typography.reader_fonts).toBe(undefined);

  await app.press("label:Pressing a button");
  await app.press("paper");
  await app.wait(300);
  expect((await theme()).sounds).toEqual({ press: "paper" });
  await app.press("label:Pressing a button: silent again");
  await app.wait(300);
  expect((await theme()).sounds?.press).toBe(undefined);
});

test("the box stands somewhere else, and is drawn with a picture", async () => {
  const { app, folder } = studio;
  await app.press("Middle");
  await app.wait(200);
  expect((await theme()).dialogue).toEqual({ position: "center" });
  await app.waitFor("Your own, whichever you take: accent, nameplate, place of the box.");
  await app.press("label:Place: as the preset has it");
  await app.wait(200);
  expect((await theme()).dialogue?.position).toBe(undefined);

  await mkdir(`${folder}/assets/ui`, { recursive: true });
  await writeFile(`${folder}/assets/ui/box.png`, await readFile(`${PICTURES}/assets/box.png`));
  await app.waitUntil(() => app.count("label:Dialogue box, edge of the picture") === 0);
  await pause(app, 600);
  await app.press("label:Dialogue box");
  await app.press("box");
  await app.waitFor("label:Dialogue box, edge of the picture");
  await app.wait(300);
  expect((await theme()).boxes.dialogue.image).toBe("box");
  await picture(app, "box-picture");
  await app.press("label:Dialogue box: plain again");
  await app.waitUntil(() => !app.shows("label:Dialogue box, edge of the picture"));
  expect((await theme()).boxes?.dialogue).toBe(undefined);
});

test("the menus have colors of their own", async () => {
  const { app } = studio;
  await app.press("label:/^Menus, background: /");
  await app.waitFor("label:Menus, background as text");
  await app.clear("label:Menus, background as text");
  await app.type("label:Menus, background as text", "#2b1d14");
  await app.submit("label:Menus, background as text");
  await app.wait(400);
  await app.keyboard.press("Escape");
  expect((await theme()).menu).toEqual({ background: "#2b1d14" });
  // The words follow: they can be read on it.
  await app.waitFor("label:/^Menus, text: #[ef]/");
  await picture(app, "menu-colors");
  await app.press("Use the preset's");
  await app.wait(200);
  expect((await theme()).menu).toBe(undefined);
  await app.press("Put mine back");
  await app.wait(200);
  expect((await theme()).menu).toEqual({ background: "#2b1d14" });
});

test("what was changed last is taken back first, whichever file it is in", async () => {
  const { app } = studio;
  const map = async () => JSON.parse(await studio.read("kuroko.json")).flowchart;
  const was = await map();
  await app.press("label:Paper");
  await until(app, async () => (await theme()).preset === "paper-novel");
  await app.press("Reading again");
  await app.press("label:/^The whole story: /");
  await until(app, async () => (await map()) === "full");
  await app.keyboard.press("mod+z");
  await until(app, async () => (await map()) === was);
  expect((await theme()).preset).toBe("paper-novel");
  await app.keyboard.press("mod+z");
  await until(app, async () => (await theme()).preset !== "paper-novel");
  await app.keyboard.press("mod+shift+z");
  await until(app, async () => (await theme()).preset === "paper-novel");
  expect(await map()).toBe(was);
  await app.keyboard.press("mod+shift+z");
  await until(app, async () => (await map()) === "full");

  // What somebody else wrote since stays, and the writer is told of it.
  const mine = JSON.parse(await studio.read("kuroko.json"));
  await studio.write("kuroko.json", JSON.stringify({ ...mine, version: "7.0.0" }, null, 2));
  await pause(app, 600);
  await app.keyboard.press("mod+z");
  await app.waitFor("kuroko.json was changed since, somewhere else.");
  expect(JSON.parse(await studio.read("kuroko.json")).version).toBe("7.0.0");
  expect(await map()).toBe("full");
  await app.keyboard.press("mod+z");
  await until(app, async () => (await theme()).preset !== "paper-novel");
});
