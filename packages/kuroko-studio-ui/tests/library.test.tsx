import { lstat, mkdir, readdir, readFile, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { openBible, type Opened, openStudio, picture, PICTURES, said, STARTER, until } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const HILL = `file:///${STARTER}/assets/bg/hill.png`;
const OTHER = `${PICTURES}/night.png`;

let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
  await studio.app.wait(300);
});
afterEach(() => studio.end());

/** The script on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

/** The way from the middle of one thing to a place in another. */
function way(from: string, to: string, at: { x: number; y: number } = { x: 0.5, y: 0.5 }) {
  const [a, b] = [studio.app.layout(from)!, studio.app.layout(to)!];
  return { x: b.x + b.width * at.x - (a.x + a.width / 2), y: b.y + b.height * at.y - (a.y + a.height / 2) };
}

test("a picture is dragged into the script", async () => {
  const { app } = studio;
  await app.press("Assets");
  await app.waitFor("label:hill");
  // Onto one that is there: it takes its place, and how it comes in stays.
  await app.dragAndHold("label:hill", way("label:hill", "label:/^Background: post office/"));
  await app.waitFor("id:held >> text:Instead of “post office”");
  expect(app.shows("id:aim")).toBe(true);
  await app.drop();
  expect(await saved()).toContain("\n@bg hill transition=fade_black(1.2s) wait\n");
  // Before the others: it is the first of them now.
  await app.drag("label:title", way("label:title", "label:Preview hill >> nth=0", { x: 0.02, y: 0.5 }));
  expect(await saved()).toContain("## start | Closing Time\n\n@bg title\n@bg hill transition");
  expect(app.shows("id:held")).toBe(false);
  expect(app.shows("id:aim")).toBe(false);
  // Between two lines.
  await app.drag("label:title", way("label:title", "text:/^You came/", { x: 0.5, y: 0.95 }));
  expect(await saved()).toContain("to come.\n\n@bg title\n\n**Rin** (smile): The register");
});

test("a picture is dragged onto the stage", async () => {
  const { app } = studio;
  await app.press("Assets");
  await app.waitFor("label:hill");
  await app.dragAndHold("label:hill", way("label:hill", "id:stage", { x: 0.5, y: 0.3 }));
  await app.waitFor("id:held >> text:From this line on");
  // Escape puts it back.
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("id:held"));
  await app.drop();
  expect((await studio.read(FILE)).includes("@bg hill")).toBe(false);

  await app.drag("label:hill", way("label:hill", "id:stage", { x: 0.5, y: 0.3 }));
  await app.waitFor("label:hill, on the stage");
  expect(await saved()).toContain("@bg hill transition=fade_black(1.2s) wait");
  await app.keyboard.press("mod+z");
  await app.waitFor("label:post office, still to be made, on the stage");
});

test("somebody comes in where they are let go", async () => {
  const { app } = studio;
  await app.press("Cast");
  const haru = "label:Hide Haru's faces";
  await app.waitFor(haru);
  await app.dragAndHold(haru, way(haru, "id:stage", { x: 0.75, y: 0.4 }));
  await app.waitFor("id:held >> text:Comes in here");
  await app.waitFor("id:stage >> label:Haru, normal");
  await app.drop();
  await app.waitFor("id:stage >> label:Haru, normal");
  expect(await saved()).toContain("\n@show haru at=right\n");
  expect(app.shows("label:Scene")).toBe(true);
});

test("a prop is put on the stage, made larger and taken away", async () => {
  const { app } = studio;
  await mkdir(`${studio.folder}/assets/props`, { recursive: true });
  await writeFile(`${studio.folder}/assets/props/paper_lantern.png`, await readFile(`${PICTURES}/face.png`));
  await app.press("Assets");
  const lantern = "label:paper lantern";
  await app.waitFor(lantern);
  await app.dragAndHold(lantern, way(lantern, "id:stage", { x: 0.3, y: 0.4 }));
  await app.waitFor("id:held >> text:Comes in here");
  await picture(app, "prop-held");
  await app.drop();
  const on = "label:paper lantern, prop";
  await app.waitFor(on);
  expect(await saved()).toMatch(/\n@prop paper_lantern at=\(0\.\d+, 0\.\d+\)\n/);

  await app.press(on);
  await app.waitFor("id:prop");
  await picture(app, "prop");
  await app.press("Take it away");
  await app.waitUntil(() => !app.shows(on));
  expect(await saved()).toContain("\n@prop paper_lantern clear\n");
});

test("a face goes to a line, and to whoever is on the stage", async () => {
  const { app } = studio;
  await app.press("Cast");
  const shy = "label:Rin: shy, still to be drawn";
  await app.waitFor(shy);
  await app.dragAndHold(shy, way(shy, "text:/^The post office on Lantern Hill/ >> nth=0"));
  await app.waitFor("id:held >> text:Says it: shy");
  await app.drop();
  expect(await saved()).toContain("**Rin** (shy): The post office on Lantern Hill closes today.");
  const stands = "id:stage >> label:/^Rin, /";
  for (let step = 0; step < 6 && !app.shows(stands); step++) {
    await app.press("label:On to the next line");
    await app.wait(80);
  }
  await app.dragAndHold(shy, way(shy, stands));
  await app.waitFor("id:held >> text:/^From “/");
  await app.drop();
  await app.waitFor("id:stage >> label:Rin, shy");
});

/** What the character looks like, large. */
const FIGURE = "id:figure >> text:Drop its picture here";

test("a page of the Bible steps aside for what is dragged out of it", async () => {
  const { app } = studio;
  await openBible(app, "Cast");
  await app.press("label:/^Rin, /");
  await app.waitFor("id:figure");
  const before = await studio.read(FILE);
  // The script and the stage are there while it is held.
  const from = app.layout(FIGURE)!;
  await app.dragAndHold(FIGURE, { x: 80, y: 40 });
  await app.waitFor("label:Scene");
  await app.waitFor("id:stage");
  const stage = app.layout("id:stage")!;
  const to = { x: stage.x + stage.width * 0.25 - (from.x + from.width / 2), y: stage.y + stage.height * 0.4 - (from.y + from.height / 2) };
  // Put back, the page is there again.
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("label:Scene"));
  await app.drop();
  expect(app.shows("id:figure")).toBe(true);
  expect(await studio.read(FILE)).toBe(before);
  // On the stage it does something, which is seen beside the script.
  await app.dragAndHold(FIGURE, to);
  await app.waitFor("id:held >> text:Comes in here");
  await app.drop();
  await app.waitFor("id:stage >> label:Rin, normal");
  expect(app.shows("label:Scene")).toBe(true);
  expect(await saved()).toContain("\n@show rin/normal at=left\n");
});

test("a sound is listened to, and comes with a line", async () => {
  const { app } = studio;
  await app.press("Assets");
  await app.waitFor("label:Listen to parting");
  await app.waitFor("text:0:33");
  await app.dragAndHold("label:parting, 0:33", way("label:parting, 0:33", "id:stage", { x: 0.5, y: 0.4 }));
  await app.waitFor("id:target");
  await app.drop();
  await app.waitUntil(() => !app.shows("id:target"));
  // Music takes the place of the music that would have begun there.
  // Where that one looped says nothing about this one.
  const script = await saved();
  expect(script).toContain("\n@bgm parting fade=2s volume=0.8\n");
  expect(script.includes("@bgm evening")).toBe(false);
  await app.drag("label:evening, 0:51", way("label:evening, 0:51", "label:/^Music: parting/ >> nth=0"));
  expect(await saved()).toContain("\n@bgm evening fade=2s volume=0.8\n");
  // It is heard by itself, where the computer has something to hear it with.
  // The first is in the list; the other ones are where the script plays it.
  await app.press("label:Listen to door >> nth=0");
  await app.waitUntil(() => app.shows("label:Stop door") || app.shows("It cannot be heard"));
  await until(app, () => !app.shows("label:Stop door"));
  // So it is by a press on its name, and the script stays as it is.
  const listened = await saved();
  await app.press("label:chime, 0:02");
  await app.wait(100);
  expect(await saved()).toBe(listened);
  // The button over it puts it in, and Enter does.
  await app.hover("label:/^chime, /");
  await app.press("label:/^Insert\\. Before “/");
  expect(await saved()).toContain("\n@se chime\n");
  await app.hover("label:parting, 0:33");
  await app.press("label:Replace. Instead of “evening”");
  expect(await saved()).toContain("\n@bgm parting fade=2s volume=0.8\n");
});

test("a press on a picture or a face shows it large, and the button there puts it in once", async () => {
  const { app } = studio;
  await app.press("text:/^You came/");
  await app.wait(200);
  const before = await studio.read(FILE);
  await app.press("Assets");
  for (const name of ["hill", "title"]) {
    await app.press(`label:${name}`);
    // Another one takes the place of the one that is open.
    await app.waitFor(`label:${name}, large`);
  }
  await app.waitFor("text:/^Before “You came/");
  expect(await saved()).toBe(before);
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("text:/^Before “You came/"));
  await app.press("label:hill");
  await app.press("Insert");
  expect((await saved()).split("@bg hill").length).toBe(2);
  expect(app.shows("text:/^Before “You came/")).toBe(false);
  // Now it is there, and another one would take its place.
  await app.press("label:hill, on the stage");
  await app.waitFor("text:It is at this line already");
  await app.keyboard.press("Escape");
  await app.press("label:title");
  await app.waitFor("text:Instead of “hill”");
  await app.keyboard.press("Escape");

  await app.press("Cast");
  const written = await saved();
  const shy = "label:Rin: shy, still to be drawn";
  await app.press(shy);
  await app.waitFor("text:Instead of “normal”");
  expect(await saved()).toBe(written);
  await app.press("Replace");
  expect(await saved()).toContain("**Rin** (shy): You came.");
});

test("Enter puts something in at once, with the button that says so", async () => {
  // Only there do the keys of a view come without a window.
  await studio.end();
  studio = await openStudio({ reducedMotion: true, platform: "linux" });
  const { app } = studio;
  await app.waitFor("id:stage");
  await app.press("text:/^You came/");
  // The stage goes there once the caret rests.
  await app.wait(200);
  await app.press("Assets");
  for (const [what, says, written] of [
    ["hill", "/^Insert\\. Before “You came/", "\n@bg hill\n"],
    ["parting", "/^Insert\\. Before “You came/", "\n@bgm parting\n"],
    ["read_letter", "Insert. Below the line at the caret", "to come.\n\n@set read_letter"],
  ]) {
    await app.clear("label:Find something to put in");
    await app.type("label:Find something to put in", what!);
    for (let i = 0; i < 6 && !app.shows(`label:${says}`); i++) await app.keyboard.press("Tab");
    await app.waitFor(`label:${says}`);
    await app.keyboard.press("Enter");
    expect(await saved()).toContain(written);
  }
  // Space only looks at it.
  const before = await saved();
  await app.clear("label:Find something to put in");
  await app.type("label:Find something to put in", "hill");
  await app.wait(100);
  for (let i = 0; i < 6 && !app.shows("text:It is at this line already"); i++) {
    await app.keyboard.press("Tab");
    if (app.shows("label:/^Insert/")) await app.keyboard.press("space");
    await app.wait(100);
  }
  await app.waitFor("text:It is at this line already");
  expect(await saved()).toBe(before);
});

test("music comes into a part without lines, and once", async () => {
  const { app } = studio;
  await studio.write(FILE, "---\nid: ch01_post_office\n---\n\n## start\n\n@bgm evening\n");
  await app.press("Assets");
  await app.waitUntil(() => !app.shows("text:/^The post office on Lantern Hill/"));
  await app.hover("label:/^parting, /");
  await app.press("label:Insert. Below the line at the caret");
  // Its caret is on it, and it is there once.
  expect(app.shows("label:Insert. Below the line at the caret")).toBe(false);
  expect(await saved()).toBe("---\nid: ch01_post_office\n---\n\n## start\n\n@bgm evening\n@bgm parting\n");
});

test("the button does what it says while the stage is still at a line that is gone", async () => {
  const { app } = studio;
  await app.press("Assets");
  await app.hover("label:/^parting, /");
  await app.waitFor("label:Replace. Instead of “evening”. Reset: Loop from, Loop to");
  await studio.write(FILE, "---\nid: ch01_post_office\n---\n\n## start\n\n@bgm evening\n");
  const button = "label:Insert. Below the line at the caret";
  // It is pressed in the very frame it says so: the stage follows the script a moment later.
  await until(app, () => app.shows(button));
  await app.press(button);
  expect(await saved()).toBe("---\nid: ch01_post_office\n---\n\n## start\n\n@bgm evening\n@bgm parting\n");
  expect(app.shows("It was not written")).toBe(false);
});

test("a variable goes into words, and between lines", async () => {
  const { app } = studio;
  await app.press("Assets");
  await app.type("label:Find something to put in", "r");
  const name = "label:/^player.name, /";
  await app.waitFor(name);
  await app.dragAndHold(name, way(name, "text:/^You came/", { x: 0, y: 0.25 }));
  await app.waitFor("id:held >> text:Its value, in these words");
  await app.drop();
  expect(await saved()).toContain("**Rin** (normal): {{player.name}}You came.");
  const affection = "label:/^affection.rin, /";
  await app.dragAndHold(affection, way(affection, "id:stage", { x: 0.5, y: 0.4 }));
  await app.waitFor("id:held >> text:Variables go into the script");
  await app.drop();
  await app.drag(affection, way(affection, "text:/You came/ >> nth=0", { x: 0.5, y: 0.95 }));
  expect(await saved()).toContain("to come.\n\n@set affection.rin");
});

test("files become part of the game where they are dropped", async () => {
  const { app, folder } = studio;
  await openBible(app, "Pictures");
  await app.dropFiles("text:Event pictures", [HILL]);
  await app.waitFor("label:hill >> nth=1");
  await until(app, () => lstat(`${folder}/assets/cg/hill.png`).then(() => true, () => false));
  // Text becomes a page of the notes.
  const elsewhere = `${folder.replace(/\/[^/]+$/, "")}/elsewhere`;
  await mkdir(elsewhere, { recursive: true });
  await writeFile(`${elsewhere}/Lamp history.txt`, "It was lit in 1911.\n");
  await app.press("Notes");
  await app.waitFor("text:/^Pages are here/");
  await app.dropFiles("text:/^Pages are here/", [`file:///${elsewhere}/Lamp%20history.txt`]);
  await app.waitFor("text:It was lit in 1911.");
  await picture(app, "notes");
});

test("the script moves on when something is held at its edge", async () => {
  const { app } = studio;
  await app.press("Assets");
  await app.waitFor("label:hill");
  const first = "text:/^The post office on Lantern Hill/ >> nth=0";
  const top = app.layout(first)!.y;
  const { x, y, height } = app.layout("label:hill")!;
  // The window is 920 high, with its status at the bottom.
  await app.dragAndHold("label:hill", { x: app.layout(first)!.x - x, y: 884 - y - height / 2 });
  await app.waitUntil(() => (app.layout(first)?.y ?? -1000) < top - 200);
  await app.keyboard.press("Escape");
  await app.drop();
  expect(said(app)).toContain("The post office on Lantern Hill");
});

test("a picture is taken in for the one that is looked at, whichever was looked at before", async () => {
  await studio.end();
  const asked: string[] = [];
  let answer: string | null = null;
  const dialogs = { "StudioDialogs.asset": (kind: string) => (asked.push(kind), answer) };
  studio = await openStudio({ reducedMotion: true, modules: { "kuroko/studio": dialogs } });
  const { app, folder } = studio;
  /** What is in every folder of pictures, by the size of each file. */
  const files = async () => {
    const sizes: Record<string, number> = {};
    for (const kind of ["bg", "cg"]) {
      const names = await readdir(`${folder}/assets/${kind}`).catch(() => []);
      for (const name of names) sizes[`${kind}/${name}`] = (await lstat(`${folder}/assets/${kind}/${name}`)).size;
    }
    return sizes;
  };
  const [before, scripts] = [await files(), await studio.read(FILE)];
  const [hill, other] = [before["bg/hill.png"]!, (await lstat(OTHER)).size];
  await openBible(app, "Pictures");

  // From a background to an event picture with no file yet. Looking and thinking better of it write nothing.
  await app.press("label:hill");
  await app.waitFor("assets/bg/hill.png");
  await app.press("label:/^last train/");
  await app.waitFor("Event pictures >> nth=1");
  await app.press("Import its file…");
  await app.wait(100);
  expect(asked).toEqual(["cg"]);
  expect(await files()).toEqual(before);
  await app.dropFiles("text:/^The last carriage/ >> nth=1", [HILL]);
  await until(app, async () => (await files())["cg/last_train.png"] === hill);
  await app.waitFor("assets/cg/last_train.png");
  expect(await files()).toEqual({ ...before, "cg/last_train.png": hill });

  // And back to a background: another file in the place of the one that is there.
  await app.press("label:hill");
  await app.waitFor("assets/bg/hill.png");
  [answer, asked.length] = [OTHER, 0];
  await app.press("Put another file in its place…");
  await app.press("role:dialog >> Replace");
  await until(app, async () => (await files())["bg/hill.png"] === other);
  expect(asked).toEqual(["bg"]);
  expect(await files()).toEqual({ ...before, "bg/hill.png": other, "cg/last_train.png": hill });

  // One of the same name in the other kind is another picture.
  await app.dropFiles("text:Event pictures", [HILL]);
  await app.press("label:hill >> nth=1");
  await app.waitFor("assets/cg/hill.png");
  await app.press("Put another file in its place…");
  await app.press("role:dialog >> Replace");
  await until(app, async () => (await files())["cg/hill.png"] === other);
  answer = HILL.slice("file:///".length);
  expect(asked).toEqual(["bg", "cg"]);
  expect(await files()).toEqual({ ...before, "bg/hill.png": other, "cg/hill.png": other, "cg/last_train.png": hill });

  // It is there when the page is opened again.
  await app.press("Close");
  await app.press("Sound");
  await app.press("Pictures");
  await app.press("label:last train");
  await app.waitFor("assets/cg/last_train.png");
  expect(await studio.read(FILE)).toBe(scripts);
});

test("what is behind everyone is taken in as what it is at that line", async () => {
  await studio.end();
  const asked: string[] = [];
  const dialogs = { "StudioDialogs.asset": (kind: string) => (asked.push(kind), null) };
  studio = await openStudio({ reducedMotion: true, modules: { "kuroko/studio": dialogs } });
  const { app } = studio;
  await app.press("label:Dusk on Lantern Hill, 17 lines");
  for (const [line, kind, key] of [
    ["text:/^Outside, the wind/", "bg", "hill"],
    ["text:/^The lamp burns/", "cg", "lamp_window"],
  ] as const) {
    await app.press(line);
    await app.waitFor(`label:Import a file for ${key}`);
    await app.press(`label:Import a file for ${key}`);
    await app.wait(100);
    expect(asked.at(-1)).toBe(kind);
  }
});
