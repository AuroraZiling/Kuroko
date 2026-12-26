import { lstat } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { DOLL, DRAWING, openBible, type Opened, openStudio, pause, picture, PICTURES, STARTER } from "./game";

let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await openBible(studio.app, "Cast");
  await studio.app.waitFor("label:New character");
});
afterEach(() => studio.end());

test("a character is made with an expression, described and drawn", async () => {
  const { app } = studio;
  await app.press("label:New character");
  await app.type("role:dialog >> label:Name", "Mio");
  await picture(app, "new-character");
  await app.press("Create");
  await app.waitFor("text:/characters.mio.yaml/");
  expect(await studio.read("characters/mio.yaml")).toContain('name: "Mio"');

  await app.press("label:Add an expression");
  await app.type("role:dialog >> label:Name", "smile");
  await app.press("Add");
  await app.waitFor("label:smile, still to be drawn");
  // It is the one that is shown large.
  await app.press("label:What to do with smile");
  await app.press("Describe for the artist…");
  await app.clear("label:Description");
  await app.type("label:Description", "A crooked grin");
  await app.press("Describe");
  await app.waitUntil(() => app.texts().includes("A crooked grin"));
  expect(await studio.read("characters/mio.yaml")).toContain("A crooked grin");

  await app.dropFiles("label:smile, still to be drawn", [`file:///${STARTER}/assets/bg/hill.png`]);
  await app.waitFor("label:smile");
  await app.waitFor("id:figure >> label:Mio, smile");
  await picture(app, "expressions");
});

test("an expression has a picture for each outfit", async () => {
  const { app } = studio;
  await app.press("Rin");
  const drawn = `file:///${PICTURES}/body.png`;
  await app.dropFiles("label:smile, still to be drawn", [drawn]);
  await app.waitFor("label:smile");
  await app.clear("label:Outfits");
  await app.type("label:Outfits", "casual, School uniform, casual");
  await app.submit("label:Outfits");
  await app.waitFor("label:school uniform");
  const card = () => studio.read("characters/rin.yaml");
  expect(await card()).toContain('outfits: ["casual", "school_uniform"]');
  // It is the same picture in both, until one of them gets its own.
  await app.press("label:school uniform");
  await app.waitFor("label:smile");
  await app.dropFiles("label:smile", [`file:///${PICTURES}/face.png`]);
  await app.wait(300);
  expect(await card()).toContain('smile: "assets/chars/rin/{outfit}/smile.png"');
  for (const outfit of ["casual", "school_uniform"]) await lstat(`${studio.folder}/assets/chars/rin/${outfit}/smile.png`);
  await picture(app, "outfits");
});

test("many expressions are searched, and one goes into the script from there", async () => {
  const { app } = studio;
  await app.press("Rin");
  // A few can be seen at a glance.
  expect(app.shows("label:Find an expression")).toBe(false);
  const card = await studio.read("characters/rin.yaml");
  const more = Array.from({ length: 12 }, (_, i) => `  mood_${i}:\n    placeholder: "Mood ${i}"\n`).join("");
  await studio.write("characters/rin.yaml", card.replace(/^expressions:\n/m, (line) => line + more));
  await app.waitFor("label:Find an expression");
  await app.type("label:Find an expression", "mood 11");
  await app.waitUntil(() => app.count("label:/still to be drawn$/") === 1);
  // To look at one changes nothing.
  const script = await studio.read("scenes/ch01_post_office.scene.md");
  await app.press("label:mood_11, still to be drawn");
  await app.waitFor("label:What to do with mood_11");
  expect(await studio.read("scenes/ch01_post_office.scene.md")).toBe(script);
  await app.hover("label:mood_11, still to be drawn");
  await app.press("label:/^Insert\\. /");
  await app.waitFor("label:Scene");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect((await studio.read("scenes/ch01_post_office.scene.md")).split("rin/mood_11").length).toBe(2);
});

test("the menu of an expression takes it away", async () => {
  const { app } = studio;
  await app.press("Rin");
  await app.press("label:shy, still to be drawn");
  await app.press("label:What to do with shy");
  await picture(app, "expression-menu");
  await app.press("Remove");
  await app.waitUntil(() => !app.shows("label:shy, still to be drawn"));
  // Another one is shown large in its place.
  await app.waitFor("label:What to do with normal");
  expect((await studio.read("characters/rin.yaml")).includes("shy")).toBe(false);
});

test("the scale and the facing of a character are set", async () => {
  const { app } = studio;
  await app.press("Rin");
  await app.press("Left");
  await app.wait(300);
  expect(await studio.read("characters/rin.yaml")).toContain('facing: "left"');
});

test("a speech bubble points at a place of its own", async () => {
  const { app } = studio;
  const card = () => studio.read("characters/rin.yaml");
  await app.press("Rin");
  await app.press("label:Speech bubbles point at a place of its own");
  await app.wait(300);
  expect(await card()).toContain("bubble_anchor: [0.5, 0.16]");
  await app.waitFor("label:Down, of the bubble's point");
  await picture(app, "bubble-point");
  await app.press("label:Speech bubbles point at a place of its own");
  await app.wait(300);
  expect(await card()).not.toContain("bubble_anchor");
});

test("a page of notes is written and read", async () => {
  const { app } = studio;
  await app.press("Notes");
  await app.press("label:New page");
  await app.type("label:Title", "The post office");
  await app.press("Create");
  await app.waitFor("label:Page");
  await app.type("label:Page", "\nIt has **one** lamp.");
  await app.waitUntil(() => app.texts().some((line) => line.includes("It has one lamp.")));
  await picture(app, "lore");
  await app.press("Read");
  await app.press("Edit");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  // Below the title, where the caret of a new page is.
  expect(await studio.read("world/the_post_office.md")).toContain("# The post office\n\nIt has **one** lamp.");
});

test("a variable is made, found where it is used, and removed", async () => {
  const { app } = studio;
  await app.press("Variables");
  await app.press("label:New variable");
  await app.type("label:Name", "letters");
  await app.press("Create");
  await app.waitUntil(() => app.texts().includes("letters"));
  expect(JSON.parse(await studio.read("kuroko.json")).variables.letters).toEqual({ type: "int", default: 0 });
  await picture(app, "variables");
  await app.press("label:/^letters, Whole number · not used yet/");
  await app.press("label:Remove this variable");
  await app.waitUntil(() => !app.texts().includes("letters"));
  // Another one leads to the lines that use it.
  await app.press("label:/^read_letter, /");
  await app.press("label:/^The Last Day of the Post Office, line .*read_letter = true/");
  await app.waitUntil(() => !app.shows("role:dialog"));
  await app.waitFor("label:Scene");
});

test("a variable is said in the line that the writer came from", async () => {
  const { app } = studio;
  const FILE = "scenes/ch01_post_office.scene.md";
  // A card has no words to say it among.
  await app.press("Write");
  await app.waitFor("label:Scene");
  await app.press("label:/^Background: post office/");
  await openBible(app, "Variables");
  await app.press("label:/^player\\.name, /");
  await app.press("role:dialog >> role:button[Say its value in this line]");
  await app.waitFor("The caret is in no line");
  await app.waitFor("label:Scene");
  await app.press("text:Haru, sit down. We'll do the shelves.");
  await app.keyboard.press("Home");
  for (let step = 0; step < 4; step += 1) await app.keyboard.press("ArrowRight");
  await app.type("label:Scene", ", ");
  const say = async () => {
    await openBible(app, "Variables");
    await app.press("label:/^player\\.name, /");
    await app.press("role:dialog >> role:button[Say its value in this line]");
    await app.wait(300);
  };
  await say();
  await app.waitFor("label:Scene");
  await app.type("label:Scene", " and");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(await studio.read(FILE)).toContain("Haru, {{player.name}} and, sit down. We'll do the shelves.");
  // The line is another one by then: nothing is written, and it is said why.
  await openBible(app, "Variables");
  const script = await studio.read(FILE);
  await studio.write(FILE, script.replace("Haru, {{player.name}} and, sit down. We'll do the shelves.", "Nothing of it is left here."));
  await app.wait(700);
  await app.press("label:/^player\\.name, /");
  await app.press("role:dialog >> role:button[Say its value in this line]");
  await app.waitFor("text:/^The line it was in is another one now/");
  expect((await studio.read(FILE)).split("{{player.name}}").length).toBe(script.split("{{player.name}}").length - 1);
});

test("a variable gets another name everywhere, and what holds is tried without changing anything", async () => {
  const { app } = studio;
  const FILE = "scenes/ch01_post_office.scene.md";
  const game = async () => [await studio.read("kuroko.json"), await studio.read(FILE)];
  const before = await game();
  await app.press("Variables");
  await app.press("label:/^persistent\\.evenings, /");
  await app.waitFor("role:dialog >> text:Does not hold at this line");
  await app.clear("role:dialog >> label:Value of persistent.evenings");
  await app.type("role:dialog >> label:Value of persistent.evenings", "2");
  await app.waitFor("role:dialog >> text:Holds at this line");
  await picture(app, "variable-uses");
  expect(await game()).toEqual(before);
  await app.clear("role:dialog >> label:Name");
  await app.type("role:dialog >> label:Name", "dusks");
  await app.waitFor("text:/gets? the new name/");
  await app.press("Save");
  await app.waitFor("persistent.evenings is called persistent.dusks now");
  const [manifest, script] = await game();
  expect(JSON.parse(manifest!).persistent_variables.dusks).toEqual({ type: "int", default: 0 });
  expect(JSON.parse(manifest!).persistent_variables.evenings).toBe(undefined);
  expect(script!).toContain("@if persistent.dusks > 0");
  expect(script!).not.toContain("persistent.evenings");
  // One step takes all of it back, in every file.
  await app.press("Take it back");
  await app.wait(400);
  expect(await game()).toEqual(before);
  // To take one away that the story asks for is asked first.
  await app.press("label:/^persistent\\.evenings, /");
  await app.press("label:Remove this variable");
  await app.waitFor("Remove persistent.evenings?");
  await app.press("Cancel");
  expect(await game()).toEqual(before);
});

test("Escape leaves a field as it was", async () => {
  const { app } = studio;
  const name = app.value("label:Name");
  await app.type("label:Name", "X");
  await app.keyboard.press("escape");
  await app.wait(300);
  expect(app.value("label:Name")).toBe(name);
  expect(app.count("label:Not saved yet")).toBe(0);
});

test("another value of a variable is tried without touching the game", async () => {
  const { app } = studio;
  const before = await studio.read("kuroko.json");
  await app.press("Variables");
  await app.press("label:affection.rin is 0 at this line");
  await app.waitFor("Set");
  await app.clear("label:Value of affection.rin");
  await app.type("label:Value of affection.rin", "40");
  await app.press("Set");
  await app.waitFor("By hand");
  await app.waitFor("label:affection.rin is 40 at this line");
  await picture(app, "by-hand");
  await app.press("By hand");
  await app.waitFor("label:affection.rin is 0 at this line");
  expect(await studio.read("kuroko.json")).toBe(before);
});

test("a drawing with layers becomes a character", async () => {
  const { app } = studio;
  await app.press("Rin");
  await app.dropFiles("text:/^Body, clothes and faces as pictures/", [`file:///${DRAWING}`]);
  await app.waitFor("Rin is drawn from Mio.psd");
  const card = () => studio.read("characters/rin.yaml");
  expect(await card()).toContain("  - image: assets/chars/rin/face/{expression}.png\n    offset: [40, 71]\n");
  // The face is moved by hand and by a pixel at a time. Without a window no picture is loaded, and nothing is as large as one.
  await app.press("label:/^face, one for each expression/");
  if (await picture(app, "layers")) {
    await app.drag("label:Move face", { x: 0, y: 12 });
    await app.keyboard.press("ArrowDown");
    await app.keyboard.press("shift+ArrowRight");
    await app.wait(500);
    const [, x, y] = /face\/\{expression\}\.png\n    offset: \[(\d+), (\d+)\]/.exec(await card())!;
    expect(Number(x)).toBe(50);
    expect(Number(y) > 80).toBe(true);
  }
  // It is shown under what they wear.
  await app.press("label:What to do with face");
  await app.press("Move down");
  await app.wait(100);
  const now = await card();
  expect(now.indexOf("/face/") < now.indexOf("/outfit/")).toBe(true);

  // An expression called something else takes its picture along.
  await app.press("label:What to do with normal");
  await app.press("Rename…");
  await app.clear("role:dialog >> label:Name");
  await app.type("role:dialog >> label:Name", "calm");
  await app.press("Rename");
  await app.waitFor("label:calm");
  await lstat(`${studio.folder}/assets/chars/rin/face/calm.png`);
});

test("a character is played with a model", async () => {
  const { app } = studio;
  const card = () => studio.read("characters/rin.yaml");
  await app.press("Rin");
  await app.dropFiles("text:/^A model of Inochi2D breathes/", [`file:///${DOLL}`]);
  await app.waitFor("rin.inp");
  await lstat(`${studio.folder}/assets/models/rin.inp`);
  expect(await card()).toContain('model:\n  file: "assets/models/rin.inp"');
  await app.waitFor("Mouth Open, found by itself");

  // What it does at rest, and for the expression that is seen.
  await app.press("label:Motion at rest");
  await app.press("role:option >> text:/^idle/");
  await app.press("label:smile");
  await app.press("label:Motion of smile");
  await app.press("role:option >> text:/^wave/");
  await app.press("label:After the motion >> Again");
  await app.press("label:Hold a part of the model");
  await app.press("role:option >> Blush");
  await app.waitFor("label:No longer hold Blush");
  await app.wait(100);
  const text = await card();
  expect(text).toContain("idle");
  for (const [what, value] of [["motion", "wave"], ["end", "repeat"], ["Blush", "1"]]) {
    expect(new RegExp(`"?${what}"?: "?${value}"?`).test(text)).toBe(true);
  }
  // Nobody has to draw them, and they are seen as they move.
  expect(app.shows("label:smile, still to be drawn")).toBe(false);
  await app.press("label:Let them talk");
  await pause(app, 700);
  if (await picture(app, "model")) {
    await app.press("The Last Lamp on Lantern Hill");
    await app.press("Dark");
    await picture(app, "model-dark");
    await app.scroll("id:figure", -600);
    await picture(app, "model-figure");
  }

  // Another name for the expression is one for what the model does, too.
  await app.press("label:What to do with smile");
  await app.press("Rename…");
  await app.clear("role:dialog >> label:Name");
  await app.type("role:dialog >> label:Name", "grin");
  await app.press("Rename");
  await app.waitFor("label:grin");
  expect(/expressions:\n    "?grin"?:/.test(await card())).toBe(true);

  await app.press("label:Back to pictures");
  await app.waitFor("text:/^A model of Inochi2D breathes/");
  expect((await card()).includes("model:")).toBe(false);
});
