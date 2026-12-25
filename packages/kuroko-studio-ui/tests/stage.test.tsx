import { afterEach, beforeEach, expect, test } from "nsh/test";

import { leadTo, type Opened, openStudio, pause, picture, said, windowed } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** Saves, and reads the line of the script that starts with `start`. */
async function written(start: string) {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return (await studio.read(FILE)).split("\n").find((line) => line.startsWith(start));
}

test("a sprite is dragged to its place in the script", async () => {
  const { app } = studio;
  await leadTo(app, "I had you down");
  const before = app.layout("label:Rin, normal");
  await app.drag("label:Rin, normal", { x: -60, y: 0 });
  const line = await written("@show rin/normal");
  const at = /at=\((0\.\d+), 1\)/.exec(line ?? "");
  expect(at).not.toBe(null);
  expect(Number(at![1]) < 0.5).toBe(true);
  expect(line).toContain("enter=slide_right(0.4s)");
  const after = app.layout("label:Rin, normal");
  expect(Math.abs(after!.x - before!.x + 60) < 8).toBe(true);
  await picture(app, "stage-dragged");
});

test("somebody changes their clothes on the stage", async () => {
  const { app } = studio;
  const card = "characters/rin.yaml";
  await studio.write(card, (await studio.read(card)).replace("expressions:", "outfits: [casual, uniform]\nexpressions:"));
  await pause(app, 600);
  await leadTo(app, "I had you down");
  await app.press("label:Rin, normal");
  await app.waitFor("id:person >> label:uniform");
  await picture(app, "person-outfit");
  await app.press("id:person >> label:uniform");
  await app.waitUntil(() => app.accessibility("id:person >> label:uniform")!.checked === "true");
  expect(await written("@show rin/normal")).toBe("@show rin/normal outfit=uniform enter=slide_right(0.4s)");
});

test("the stage shows each place that is written, also where nothing leads", async () => {
  const { app } = studio;
  const alone = "\n## alone\n\n@show rin/normal\n\nNobody comes here.\n";
  await studio.write(FILE, (await studio.read(FILE)).trimEnd() + "\n" + alone);
  await app.waitFor("text:Nobody comes here.");
  for (const line of ["text:/^You came/", "text:Nobody comes here."]) {
    await app.waitFor(line);
    await app.press(line);
    await app.waitUntil(() => said(studio.app).includes(line.includes("You") ? "You came" : "Nobody comes"));
    for (let round = 1; round <= 3; round++) {
      const before = app.layout("label:Rin, normal")!.x;
      await app.drag("label:Rin, normal", { x: -40, y: 0 });
      await app.wait(700);
      expect(Math.abs(app.layout("label:Rin, normal")!.x - before + 40) < 8).toBe(true);
    }
  }
});

test("the arrow keys place a sprite as well", async () => {
  const { app } = studio;
  if (!(await windowed(app, "keys on a sprite"))) return;
  await leadTo(app, "I had you down");
  // Back over the buttons before the one that was pressed last, and the words.
  for (let tab = 0; tab < 5; tab++) await app.keyboard.press("shift+tab");
  await app.keyboard.press("right");
  await app.keyboard.press("right");
  await app.keyboard.press("shift+up");
  await app.wait(700);
  expect(await written("@show rin/normal")).toContain("at=(0.52, 0.95)");
  // Enter opens what there is to change, and Space chooses there: neither goes on in the story.
  await app.keyboard.press("enter");
  await app.waitFor("id:person");
  await app.wait(200);
  await app.keyboard.press("right");
  await app.keyboard.press("space");
  await app.waitUntil(() => app.count("label:Rin, normal") === 0);
  expect(said(app)).toContain("I had you down");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.count("id:person") === 0);
  // Whoever goes away before the keys rest has moved them all the same.
  await app.keyboard.press("right");
  await app.keyboard.press("mod+4");
  expect(await written("@show rin")).toContain("at=(0.53, 0.95)");
});

test("the transport leads the story and the caret", async () => {
  const { app } = studio;
  expect(app.enabled("label:Back one line")).toBe(false);
  await leadTo(app, "The register needs a name");
  await app.press("label:Back one line");
  await app.waitUntil(() => said(studio.app).includes("I had you down"));
  await app.press("label:From the beginning");
  await app.waitUntil(() => said(studio.app).includes("closes today"));
  await app.press("label:Play from here");
  await app.waitFor("label:Stop");
  await app.press("label:Stop");
  await app.waitFor("label:Play from here");
});

test("the safe area shows and hides", async () => {
  const { app } = studio;
  expect(app.count("id:safe-area")).toBe(0);
  await app.press("label:Safe area");
  await app.waitFor("id:safe-area");
  await app.press("label:Safe area");
  await app.waitUntil(() => app.count("id:safe-area") === 0);
});

test("the sound is let in and shut out", async () => {
  const { app } = studio;
  await app.press("label:Let it be heard");
  await app.waitFor("label:Mute");
  await app.press("label:Mute");
  await app.waitFor("label:Let it be heard");
});
