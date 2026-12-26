import { type App, expect, test } from "nsh/test";

import { leadTo, type Opened, openStudio, pause, said } from "./game";

// What the arrow keys move on the stage is written a moment later. Whatever comes in between, it is written once, at the
// line it was moved at.

const FILE = "scenes/ch01_post_office.scene.md";
const RIN = "label:Rin, smile";

/** Longer than the keys rest before the place is written. */
const RESTED = 700;

/** With the stage as large as the game, a test finds a view where it is seen. */
const LARGE = { sizes: { stage: 1312 }, lists: { scenes: false } };

/** Opens the starter game at the line of the register. Without a window, keys come to a view only as they do on Linux. */
async function atRegister(change: (text: string) => string = (text) => text, kept: object = {}): Promise<Opened> {
  const studio = await openStudio({ reducedMotion: true, platform: "linux" }, { ...kept });
  const { app } = studio;
  if (kept === LARGE) app.setViewport(1900, 1060);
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

const REGISTER = "**Rin** (smile): The register needs a name for today's helper. Write it properly; it's the last page.";
/** The script with the line of the register twice, one after the other. */
const twins = (text: string) => text.replace(REGISTER, `${REGISTER}\n\n${REGISTER}`);
/** Only the first of them says something else. */
const first = (text: string) => text.replace(REGISTER, "**Rin** (smile): The register is full.");

for (const what of ["Rin", "the lamp"]) {
  test(`${what}, moved at a line that somebody else changes, does not move at the same line below it`, async () => {
    const studio = await atRegister((text) => (what === "Rin" ? twins(text) : lamp(twins(text))));
    const { app, folder, read, write, end } = studio;
    const step = async () => {
      await hold(app);
      if (what === "the lamp") await app.keyboard.press("tab");
      await app.keyboard.press("right");
    };
    const came = what === "Rin" ? "@move rin at=(0.51, 1)" : "@prop lamp at=(0.81, 0.4)";
    const before = await read(FILE);
    await step();
    const other = first(before);
    await write(FILE, other);
    await pause(app, 300);
    const caret = where(app);
    await app.wait(RESTED);
    expect(app.shows("text:/^The line was changed since/")).toBe(true);
    expect(await script(studio)).toBe(other);
    expect(where(app)).toEqual(caret);
    // It is in no file later either, and not in the game when it is opened again.
    await app.press("The Last Lamp on Lantern Hill");
    await app.press("Close the game");
    await app.waitFor("New game");
    expect(await read(FILE)).toBe(other);
    await app.press("label:Open The Last Lamp on Lantern Hill");
    await app.waitFor("id:stage");
    await app.wait(RESTED);
    expect({ folder, same: (await script(studio)) === other }).toEqual({ folder, same: true });
    await end();
  });

  test(`${what}, moved at the first of two equal lines, moves there once although another line is changed`, async () => {
    const studio = await atRegister((text) => (what === "Rin" ? twins(text) : lamp(twins(text))));
    const { app, read, write, end } = studio;
    const came = what === "Rin" ? "@move rin at=(0.51, 1)" : "@prop lamp at=(0.81, 0.4)";
    const before = await read(FILE);
    await hold(app);
    if (what === "the lamp") await app.keyboard.press("tab");
    await app.keyboard.press("right");
    const other = before.replace("And I have a train.", "And I have a bus.");
    await write(FILE, other);
    await pause(app, 300);
    await app.wait(RESTED);
    const after = await script(studio);
    expect(delta(other, after)).toEqual({ gone: [], came: [came] });
    expect(after).toContain(`to come.\n\n${came}\n\n${REGISTER}\n\n${REGISTER}`);
    await app.keyboard.press("mod+z");
    expect(await script(studio)).toBe(other);
    await app.keyboard.press("mod+shift+z");
    expect(await script(studio)).toBe(after);
    await end();
  });
}

test("what is held in the hand while somebody else writes goes to the line it was taken up at, or nowhere", async () => {
  for (const [other, came] of [
    [first, []],
    [(text: string) => text.replace("And I have a train.", "And I have a bus."), ["@move rin at=("]],
  ] as const) {
    const studio = await atRegister(twins, LARGE);
    const { app, read, write, end } = studio;
    await app.dragAndHold(RIN, { x: 60, y: 0 });
    const text = other(await read(FILE));
    await write(FILE, text);
    await pause(app, 300);
    await app.drop();
    await app.wait(RESTED);
    const after = await script(studio);
    const { gone, came: new_ } = delta(text, after);
    expect({ gone, came: new_.map((line) => line.slice(0, 14)) }).toEqual({ gone: [], came: [...came] });
    if (came.length > 0) expect(after.indexOf("@move rin")).toBeLessThan(after.indexOf(REGISTER));
    await end();
  }
});

test("words that are typed on the stage are not written over the same words elsewhere", async () => {
  const studio = await atRegister(twins, LARGE);
  const { app, read, write, end } = studio;
  await app.press("label:Change the words");
  await app.waitFor("label:The words");
  await app.type("label:The words", " Please.");
  const text = first(await read(FILE));
  await write(FILE, text);
  await pause(app, 300);
  await app.keyboard.press("enter");
  await app.wait(RESTED);
  expect(await script(studio)).toBe(text);
  await end();
});

test("a step is let go of where its line is there twice, or gone, or without who made it", async () => {
  const cases: { readonly [what: string]: [change: (text: string) => string, other: (text: string) => string, why: string] } = {
    "one of two equal lines goes": [twins, (text) => text.replace(`${REGISTER}\n\n`, ""), "/^The same line is there more than once/"],
    "the line goes": [(text) => text, (text) => text.replace(`${REGISTER}\n\n`, ""), "/^The line was taken out/"],
    "nobody comes in before it": [(text) => text, (text) => text.replace("@show rin/normal enter=slide_right(0.4s)\n\n", ""), "/is not on the stage there any more/"],
  };
  for (const [what, [change, other, why]] of Object.entries(cases)) {
    const studio = await atRegister(change);
    const { app, read, write, end } = studio;
    await hold(app);
    await app.keyboard.press("right");
    const text = other(await read(FILE));
    await write(FILE, text);
    await pause(app, 300);
    await app.wait(RESTED);
    expect({ what, says: app.shows(`text:${why}`), same: (await script(studio)) === text }).toEqual({ what, says: true, same: true });
    await end();
  }
});
