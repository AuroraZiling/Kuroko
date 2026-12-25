import { afterEach, beforeEach, expect, test } from "nsh/test";

import { leadTo, type Opened, openStudio, picture, said } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
let studio: Opened;
beforeEach(async () => {
  // The stage is as large as the game: a test finds a view where it would be without the frame that fits it in.
  studio = await openStudio({ reducedMotion: true }, { sizes: { stage: 1312 }, lists: { scenes: false } });
  studio.app.setViewport(1900, 1060);
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** Saves, and reads the script. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

/** Saves, and reads the line of the script that starts with `start`. */
const written = async (start: string) => (await saved()).split("\n").find((line) => line.startsWith(start));

/** Presses the picture behind everyone where nobody stands. */
async function openScenery() {
  await studio.app.press("id:stage >> label:/^(Background|Event picture): /", { position: { x: 60, y: 200 } });
  await studio.app.waitFor("id:scenery");
}


test("somebody's expression and place are chosen beside them", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  await app.press("label:Rin, normal");
  await app.waitFor("id:person");
  await picture(app, "stage-person");
  await app.press("id:person >> label:/^smile/");
  await app.waitFor("label:Rin, smile");
  expect(await written("**Rin** (smile): You came.")).toContain("I had you down");
  // It stays open, to try another one.
  await app.press("id:person >> label:/^shy/");
  await app.waitFor("label:Rin, shy");
  await app.press("id:person >> label:Left");
  await app.waitFor("id:person >> text:Left");
  expect(await saved()).toContain("@show rin/normal at=left enter=slide_right(0.4s)\n\n**Rin** (shy): You came.");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("id:person") === 0);
});

test("the picture behind everyone is chosen, or named", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  await openScenery();
  await picture(app, "stage-scenery");
  await app.press("id:scenery >> label:hill");
  await app.waitFor("id:stage >> label:Background: hill");
  expect(await saved()).toContain("@endif\n\n@bg hill\n@se door\n@show rin/normal");
  // The cards below it are still drawn: each is told of its new place.
  await app.wait(300);
  expect(app.count("text:Haru leaves")).toBe(1);
  await app.type("id:scenery >> label:Find a picture, or name a new one", "Old Harbor");
  await app.press("id:scenery >> label:/^old_harbor/");
  await app.waitFor("id:stage >> label:Background: old_harbor");
  expect(await saved()).toContain("@bg old_harbor\n@se door");
});

test("the words are typed over where they stand", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  await app.press("label:Change the words");
  await app.waitFor("label:The words");
  expect(app.value("label:The words")).toBe("You came. {w=0.3}I had you down as somebody who'd {wave}mean{/wave} to come.");
  await app.type("label:The words", " So");
  // The script has them soon, and what is typed next goes on after them.
  await app.waitFor("text:/to come. So$/");
  await app.type("label:The words", " there.");
  await app.keyboard.press("enter");
  await app.waitUntil(() => app.count("label:The words") === 0);
  expect(await written("**Rin** (normal): You came.")).toContain("{/wave} to come. So there.");
  // The keyboard is still on the words.
  await app.keyboard.press("enter");
  await app.waitFor("label:The words");
  await app.type("label:The words", " Never mind.");
  await app.wait(400);
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("label:The words") === 0);
  expect(await written("**Rin** (normal): You came.")).not.toContain("Never mind");
});

test("words with a broken tag stay where they are typed", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  await app.press("label:Change the words");
  await app.waitFor("label:The words");
  await app.type("label:The words", " {wave");
  await app.keyboard.press("enter");
  await app.waitFor("text:/never closed/");
  expect(await written("**Rin** (normal): You came.")).not.toContain("{wave ");
  await app.type("label:The words", "}!{/wave}");
  await app.keyboard.press("enter");
  await app.waitUntil(() => app.count("label:The words") === 0);
  expect(await written("**Rin** (normal): You came.")).toContain("to come. {wave}!{/wave}");
});

test("the newest line of a page is typed over as well", async () => {
  const { app } = studio;
  const [head] = (await studio.read(FILE)).split(/^## /m);
  await studio.write(FILE, `${head}## start\n\n@mode nvl\n\nOnce there was a hill.\n\nOn it stood a lamp.\n`);
  await app.waitFor("text:Once there was a hill.");
  await app.press("text:On it stood a lamp.");
  await app.waitUntil(() => said(app).includes("On it stood"));
  await app.press("label:Change the words");
  await app.waitFor("label:The words");
  await app.type("label:The words", " It was lit.");
  await app.keyboard.press("enter");
  await app.waitUntil(() => said(app).includes("On it stood a lamp. It was lit."));
  expect(said(app)).toContain("Once there was a hill.");
  expect(await saved()).toContain("On it stood a lamp. It was lit.\n");
});

test("what was changed on the stage is taken back from there", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  for (const editor of ["Visual", "Source"]) {
    await app.press(`text:${editor}`);
    await app.wait(300);
    await app.press("label:Rin, normal");
    await app.waitFor("id:person");
    await app.press("id:person >> label:/^smile/");
    await app.waitFor("label:Rin, smile");
    await app.keyboard.press("escape");
    await app.waitUntil(() => app.count("id:person") === 0);
    await app.keyboard.press("mod+z");
    await app.waitFor("label:Rin, normal");
    await app.keyboard.press("mod+shift+z");
    await app.waitFor("label:Rin, smile");
    await app.keyboard.press("mod+z");
    await app.waitFor("label:Rin, normal");
    expect(await written("**Rin** (normal): You came.")).toContain("I had you down");
  }
});

test("beside the look the stage is only looked at, and leads to the script at the same line", async () => {
  const { app } = studio;
  const before = await saved();
  await leadTo(app, "I had you down");
  await app.press("Look");
  await app.waitFor("Edit in Write");
  expect(app.count("id:stage >> label:Rin, normal")).toBe(0);
  expect(app.count("id:stage >> label:Change the words")).toBe(0);
  // A press is one in the game: it finishes the line, and goes on. The arrows move nobody.
  for (let press = 0; press < 2; press++) {
    await app.press("id:stage", { position: { x: 60, y: 200 } });
    await app.wait(100);
  }
  expect(said(app)).toContain("The register needs a name");
  await app.press("label:Back one line");
  await app.waitUntil(() => said(app).includes("I had you down"));
  await app.keyboard.press("arrowleft");
  await app.wait(700);
  expect(await saved()).toBe(before);

  await app.press("Edit in Write");
  await app.waitFor("label:Scene");
  expect(said(app)).toContain("I had you down");
  await app.press("id:stage >> label:Rin, normal");
  await app.waitFor("id:person");
  await app.press("id:person >> label:/^smile/");
  await app.waitFor("id:stage >> label:Rin, smile");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("id:person") === 0);
  expect(await written("**Rin** (smile): You came.")).toContain("I had you down");
});

test("what was begun on the stage is written where it was begun", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  await app.press("label:Change the words");
  await app.waitFor("label:The words");
  await app.type("label:The words", " Really.");
  await app.keyboard.press("mod+4");
  await app.waitFor("Edit in Write");
  expect(app.count("label:The words")).toBe(0);
  expect(await written("**Rin** (normal): You came.")).toContain("{/wave} to come. Really.");
});

test("who and what is on the stage is changed below it", async () => {
  const { app } = studio;
  // Before a caret is anywhere, it tells of the first line.
  await app.waitFor("Narration");
  await app.waitFor("label:Picture behind everyone");
  await leadTo(app, "I had you down");
  // Beside the form of the line it is one row, until it is opened. Then it stays so.
  expect(app.shows("label:Picture behind everyone")).toBe(false);
  await app.press("label:/^On the stage: Rin/");
  // The form of the line has how the speaker looks: that is not asked for twice.
  expect(app.count("label:Rin: expression")).toBe(0);
  await app.press("label:Expression");
  await app.press("shy");
  await app.waitFor("id:stage >> label:Rin, shy");
  await app.press("label:Rin: place");
  await app.press("Right");
  expect(await written("@show rin")).toBe("@show rin/normal at=right enter=slide_right(0.4s)");
  expect(await written("**Rin** (shy): You came.")).toContain("I had you down");
});

test("while it plays, a press is one in the game", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  await app.press("label:Play from here");
  await app.waitFor("label:Stop");
  expect(app.count("id:stage >> label:/^Background: /")).toBe(0);
  await app.press("id:stage", { position: { x: 60, y: 200 } });
  await app.waitFor("label:Play from here");
  expect(app.count("id:stage >> label:/^Background: /")).toBe(1);
});
