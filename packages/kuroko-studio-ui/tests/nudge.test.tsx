import { type App, expect, test } from "nsh/test";

import { leadTo, type Opened, openStudio, pause, said } from "./game";

// What the arrow keys move on the stage is written a moment later. Whatever comes in between, it is written once, at the
// line it was moved at.

const FILE = "scenes/ch01_post_office.scene.md";
const RIN = "label:Rin, smile";

/** Longer than the keys rest before the place is written. */
const RESTED = 700;

/** Opens the starter game at the line of the register. Without a window, keys come to a view only as they do on Linux. */
async function atRegister(change: (text: string) => string = (text) => text): Promise<Opened> {
  const studio = await openStudio({ reducedMotion: true, platform: "linux" });
  const { app } = studio;
  await app.waitFor("id:stage");
  const [text, changed] = [await studio.read(FILE), change(await studio.read(FILE))];
  if (changed !== text) {
    await studio.write(FILE, changed);
    await pause(app, 600);
  }
  await leadTo(app, "The register needs a name");
  return studio;
}

/** Gives the keyboard to Rin on the stage. */
async function hold(app: App): Promise<void> {
  await app.press(RIN);
  await app.wait(300);
  await app.keyboard.press("escape");
  await app.wait(300);
}

/** The script on disk once everything is saved. */
async function script({ app, read }: Opened): Promise<string> {
  await app.keyboard.press("mod+s");
  await app.wait(100);
  return read(FILE);
}

/** What was taken out of a text, and what came into it, line by line. */
function delta(before: string, after: string): { gone: string[]; came: string[] } {
  const less = (from: string[], what: string[]) => {
    const rest = [...what];
    return from.filter((line) => {
      const at = rest.indexOf(line);
      if (at >= 0) rest.splice(at, 1);
      return at < 0 && line !== "";
    });
  };
  const [was, now] = [before.split("\n"), after.split("\n")];
  return { gone: less(was, now), came: less(now, was) };
}

/** Where the foot of the window says that the writer is. */
const where = (app: App) => app.texts("text:/ · #/");

const NEXT: { readonly [what: string]: (app: App) => Promise<void> } = {
  "nothing": (app) => app.wait(RESTED),
  "a line back": (app) => app.keyboard.press("PageUp"),
  "a line on": (app) => app.keyboard.press("PageDown"),
  "saving": (app) => app.keyboard.press("mod+s"),
  "another workspace": (app) => app.keyboard.press("mod+2"),
  "the first line of the game": (app) => app.press("label:From the beginning"),
  "another line of the script": (app) => app.press("text:/^You came/"),
};

for (const [what, go] of Object.entries(NEXT)) {
  test(`a sprite that was nudged is written where it stood, and then comes ${what}`, async () => {
    const studio = await atRegister();
    const { app, read, end } = studio;
    const before = await read(FILE);
    await hold(app);
    await app.keyboard.press("right");
    await app.keyboard.press("right");
    await go(app);
    const after = await script(studio);
    // The way they came in is as it was, and the move is right before the line.
    expect({ what, ...delta(before, after) }).toEqual({ what, gone: [], came: ["@move rin at=(0.52, 1)"] });
    expect(after).toContain("to come.\n\n@move rin at=(0.52, 1)\n\n**Rin** (smile): The register");
    // Nothing is written over it later, and nobody is taken elsewhere.
    const [caret, stage] = [where(app), said(app)];
    await app.wait(RESTED);
    expect({ what, same: (await script(studio)) === after }).toEqual({ what, same: true });
    expect({ what, caret: where(app), stage: said(app) }).toEqual({ what, caret, stage });
    // All the steps are one, to be taken back and done again.
    if (what === "another workspace") await app.keyboard.press("mod+1");
    await app.keyboard.press("mod+z");
    expect({ what, back: (await script(studio)) === before }).toEqual({ what, back: true });
    await app.keyboard.press("mod+shift+z");
    expect({ what, again: (await script(studio)) === after }).toEqual({ what, again: true });
    await end();
  });
}

/** The script with a lamp that stands beside Rin. */
const lamp = (text: string) => text.replace("@show rin/normal enter", "@prop lamp at=(0.8, 0.4) size=0.2\n@show rin/normal enter");

for (const what of ["nothing", "a line back", "another workspace"]) {
  test(`a prop that was nudged is written where it stood, and then comes ${what}`, async () => {
    const studio = await atRegister(lamp);
    const { app, read, end } = studio;
    const before = await read(FILE);
    await hold(app);
    // The lamp comes after her.
    await app.keyboard.press("tab");
    await app.keyboard.press("left");
    await NEXT[what]!(app);
    const after = await script(studio);
    expect(delta(before, after)).toEqual({ gone: [], came: ["@prop lamp at=(0.79, 0.4)"] });
    expect(after).toContain("to come.\n\n@prop lamp at=(0.79, 0.4)\n\n**Rin** (smile): The register");
    await end();
  });
}

test("a prop and somebody who were both nudged are both written", async () => {
  const studio = await atRegister(lamp);
  const before = await studio.read(FILE);
  await hold(studio.app);
  for (const key of ["right", "tab", "left"]) await studio.app.keyboard.press(key);
  expect(delta(before, await script(studio)).came).toEqual(["@move rin at=(0.51, 1)", "@prop lamp at=(0.79, 0.4)"]);
  await studio.end();
});

test("undoing right after a nudge takes back the nudge, and what others wrote meanwhile stays", async () => {
  const studio = await atRegister();
  const { app, read, write, end } = studio;
  const before = await read(FILE);
  await hold(app);
  await app.keyboard.press("right");
  await app.keyboard.press("mod+z");
  expect((await script(studio)) === before).toBe(true);
  await app.wait(RESTED);
  expect((await script(studio)) === before).toBe(true);

  // Another line is written by another program: both are there.
  await hold(app);
  await app.keyboard.press("right");
  await write(FILE, before.replace("And I have a train.", "And I have a bus."));
  await pause(app, 600);
  expect(delta(before, await script(studio))).toEqual({ gone: ["**Rin** (sad): And I have a train."], came: ["@move rin at=(0.51, 1)", "**Rin** (sad): And I have a bus."] });

  // And where the line itself is another one now, the step is told of and not written anywhere.
  await app.press("text:/^The register needs a name/");
  await app.wait(300);
  await hold(app);
  await app.keyboard.press("right");
  const other = (await read(FILE)).replace("The register needs a name for today's helper.", "The register is full.");
  await write(FILE, other);
  await pause(app, 300);
  await app.wait(RESTED);
  expect(await script(studio)).toBe(other);
  await end();
});
