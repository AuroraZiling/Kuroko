import { lstat } from "fs/promises";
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
  await pause(app, 1500);
  expect(app.value(title)).toBe("The Third Lamp");
  await app.submit(title);
  await until(app, async () => JSON.parse(await read("kuroko.json")).title === "The Third Lamp");
});
