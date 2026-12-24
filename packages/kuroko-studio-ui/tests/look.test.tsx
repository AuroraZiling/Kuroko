import { lstat, mkdir, readFile, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, PICTURES, until } from "./game";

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
  // Without a window the way back starts at the end of the page, past everything on it.
  await app.press("label:/^Dialogue text: /");
  await app.waitFor("label:Dialogue text as text");
  await app.keyboard.press("Escape");
  await app.wait(200);
  for (let tab = 0; tab < 100 && (await theme()).preset === "paper-novel"; tab++) {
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
  await app.drag("label:Outline", { x: 60, y: 0 });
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
  await app.waitFor("Your own, whichever you take: accent, nameplate, outline, shadow.");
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
  await app.wait(600);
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

test("the game has an icon", async () => {
  const { app } = studio;
  await app.press("Title screen");
  await app.dropFiles("Choose an icon…", [`file:///${PICTURES}/body.png`]);
  await app.waitFor("Choose another icon…");
  const icon = async () => JSON.parse(await studio.read("kuroko.json")).icon;
  expect(await icon()).toBe("assets/ui/icon.png");
  expect(await there("assets/ui/icon.png")).toBe(true);
  await picture(app, "icon");
  await app.press("Use Kuroko's");
  await app.waitFor("Choose an icon…");
  expect(await icon()).toBe(undefined);
});

test("values on screen are named, added and moved", async () => {
  const { app } = studio;
  await app.press("Values on screen");
  await app.press("label:Top left");
  await app.wait(200);
  expect((await theme()).hud.position).toBe("top-left");
  // The arrow keys lead through the corners.
  const corner = async () => (await theme()).hud.position;
  await app.type("label:Name of value 1", "");
  for (let tab = 0; tab < 6 && (await corner()) === "top-left"; tab++) {
    await app.keyboard.press("tab");
    await app.keyboard.press("ArrowRight");
    await app.wait(50);
  }
  expect(await corner()).toBe("top-right");
  await app.keyboard.press("ArrowRight");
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
  // Without any, the page says what they are for.
  await app.press("label:/^Take .* away$/");
  await app.waitFor("Keep something in sight");
});

test("players get a map of the story, and scenes to play again", async () => {
  const { app } = studio;
  const manifest = async () => JSON.parse(await studio.read("kuroko.json"));
  const choose = async (list: string, title: string) => {
    await app.press(`label:${list}`);
    await app.press(title);
    await app.wait(300);
  };
  await app.press("Reading again");
  expect(app.shows("label:Leave a part out")).toBe(false);
  await app.press("label:/^What was read: /");
  await app.wait(300);
  expect((await manifest()).flowchart).toBe("visited");
  await choose("Leave a part out", "To Whoever Stays Last");
  expect((await manifest()).flowchart).toEqual({ show: "visited", hidden: ["ch01_post_office#read"] });
  await app.press("label:Show To Whoever Stays Last again");
  await app.wait(300);
  expect((await manifest()).flowchart).toBe("visited");

  await app.press("Add a scene");
  await app.waitFor("label:Where scene 1 begins");
  await choose("Where scene 1 begins", "The Hill at Dusk");
  // It is called after its beginning until it gets a name of its own.
  expect((await manifest()).replays).toEqual([{ title: "The Hill at Dusk", scene: "ch02_dusk", first: "start" }]);
  await choose("Where scene 1 ends", "Until It Goes Out");
  await app.clear("label:Name of scene 1");
  await app.type("label:Name of scene 1", "The hill");
  await app.submit("label:Name of scene 1");
  await app.wait(300);
  expect((await manifest()).replays).toEqual([{ title: "The hill", scene: "ch02_dusk", first: "start", last: "lamp" }]);
  await choose("Where scene 1 begins", "The Hill at Dusk");
  expect((await manifest()).replays[0].title).toBe("The hill");
  await picture(app, "again");
  await app.press("label:Take The hill away");
  await app.press("label:/^No map: /");
  await app.wait(300);
  expect((await manifest()).replays).toBe(undefined);
  expect((await manifest()).flowchart).toBe(undefined);
});

test("sharing says what players would come across", async () => {
  const { app, read, write } = studio;
  await app.press("Share");
  await app.waitFor("text:/^11 files are still to be made/");
  await picture(app, "share");
  expect(app.accessibility("role:button[Export for Web]")!.disabled).toBe(false);
  await app.press("See which");
  const missing = () => app.accessibility("role:tab[Missing files 11]")?.selected;
  await app.waitUntil(() => missing() === true);
  // A game that is broken is not exported.
  const scene = "scenes/ch01_post_office.scene.md";
  await write(scene, `${(await read(scene)).trimEnd()}\n\n@jump nowhere_at_all\n`);
  await app.press("Share");
  await app.waitFor("text:/to solve before it can be exported/");
  expect(app.accessibility("role:button[Export for Web]")!.disabled).toBe(true);
  await picture(app, "share-broken");
  await app.press("See it");
  await app.waitUntil(() => missing() === false);
  // From the cover it is one step to the title screen.
  await app.press("Share");
  await app.press("label:Change the title screen");
  await app.waitFor("label:/^Title screen: /");
  expect(app.shows("label:Title of the game")).toBe(false);
});

test("how the files of an export travel", async () => {
  const { app } = studio;
  const settings = async () => JSON.parse(await studio.read("kuroko.json")).export ?? {};
  await app.press("Share");
  await app.press("role:switch[Smaller pictures]");
  await app.press("role:switch[All files in one]");
  await app.wait(200);
  expect(await settings()).toEqual({ webp: true, pack: true });
  expect(app.accessibility("role:switch[Smaller pictures]")!.checked).toBe("true");
  await app.press("role:switch[Smaller pictures]");
  await app.wait(200);
  expect(await settings()).toEqual({ pack: true });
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

test("a field that is not typed in shows what changes elsewhere", async () => {
  const { app, read, write } = studio;
  await app.press("Share");
  const title = "label:Title of the game";
  await app.waitFor(title);
  await app.type(title, "");
  const other = (await read("kuroko.json")).replace("The Last Lamp on Lantern Hill", "The Second Lamp");
  await write("kuroko.json", other);
  await app.waitUntil(() => app.value(title) === "The Second Lamp");
  // What was typed stays.
  await app.clear(title);
  await app.type(title, "The Third Lamp");
  await write("kuroko.json", other.replace("The Second Lamp", "The Fourth Lamp"));
  await app.wait(1500);
  expect(app.value(title)).toBe("The Third Lamp");
  await app.submit(title);
  await until(app, async () => JSON.parse(await read("kuroko.json")).title === "The Third Lamp");
});
