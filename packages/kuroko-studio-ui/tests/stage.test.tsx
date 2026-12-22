import { type AccessibilityNode, afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, windowed } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.press("Stage and script");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** What the stage says. */
const said = () => {
  const words = (node: AccessibilityNode): string => `${node.name} ${node.children.map(words).join(" ")}`;
  const stage = studio.app.accessibility("id:stage");
  return stage === null ? "" : words(stage);
};

/** Goes on until the story is at `text`. */
async function until(text: string) {
  for (let step = 0; step < 12; step++) {
    if (said().includes(text)) return;
    await studio.app.press("label:On to the next line");
    await studio.app.wait(60);
  }
  throw new Error(`the stage never said ${text}, but ${said()}`);
}

/** Saves, and reads the line of the script that starts with `start`. */
async function written(start: string) {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return (await studio.read(FILE)).split("\n").find((line) => line.startsWith(start));
}

test("a sprite is dragged to its place in the script", async () => {
  const { app } = studio;
  await until("I had you down");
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

test("the stage shows each place that is written, also where nothing leads", async () => {
  const { app } = studio;
  const alone = "\n## alone\n\n@show rin/normal\n\nNobody comes here.\n";
  await studio.write(FILE, (await studio.read(FILE)).trimEnd() + "\n" + alone);
  for (const line of ["text:/^You came/", "text:Nobody comes here."]) {
    await app.waitFor(line);
    await app.press(line);
    await app.waitUntil(() => said().includes(line.includes("You") ? "You came" : "Nobody comes"));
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
  await until("I had you down");
  // Back over the buttons before the one that was pressed last.
  for (let tab = 0; tab < 4; tab++) await app.keyboard.press("shift+tab");
  await app.keyboard.press("right");
  await app.keyboard.press("right");
  await app.keyboard.press("shift+up");
  await app.wait(700);
  expect(await written("@show rin/normal")).toContain("at=(0.52, 0.95)");
});

test("the transport leads the story and the caret", async () => {
  const { app } = studio;
  expect(app.enabled("label:Back one line")).toBe(false);
  await until("The register needs a name");
  await app.press("label:Back one line");
  await app.waitUntil(() => said().includes("I had you down"));
  await app.press("label:From the beginning");
  await app.waitUntil(() => said().includes("closes today"));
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
