import { readFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { BAND, clear, contents, drawnAs, openBand, openBible, type Opened, pause, picture, PICTURES } from "./game";

// Something new never takes the place of what is there: Sena of Midnight Band has a `smile`, and keeps it however
// another one is written.

const CARD = "characters/sena.yaml";
const SMILE = "assets/chars/sena_smile.png";

let studio: Opened;
let before: { [file: string]: string };
beforeEach(async () => {
  studio = await openBand({ reducedMotion: true });
  await openBible(studio.app, "Cast");
  await studio.app.press("Sena");
  await studio.app.waitFor("id:figure");
  before = await contents(studio.folder);
});
afterEach(async () => {
  await clear(`${studio.folder}-art`).catch(() => {});
  await studio.end();
});

/** The files that are not as they were, and `+` before those that are new. */
async function changed(): Promise<string[]> {
  const now = await contents(studio.folder);
  const gone = Object.keys(before).filter((file) => !(file in now)).map((file) => `-${file}`);
  return [...Object.entries(now).flatMap(([file, content]) => (before[file] === content ? [] : [file in before ? file : `+${file}`])), ...gone].sort();
}

const field = "role:dialog >> label:Name";

/** Whether a button cannot be pressed. */
const closed = (label: string) =>
  studio.app.press(`role:dialog >> ${label}`).then(
    () => false,
    (error: unknown) => String(error).includes("is disabled"),
  );

test("an expression cannot be added under the name of another, however it is written", async () => {
  const { app } = studio;
  await app.press("label:Add an expression");
  for (const words of ["Smile", "  smile ", "SMILE!!", "smile_"]) {
    await app.clear(field);
    await app.type(field, words);
    await app.waitFor("text:Sena has smile already.");
    expect(await closed("Add")).toBe(true);
    await app.submit(field);
    expect(app.shows("text:Sena has smile already.")).toBe(true);
  }
  await picture(app, "names-taken");
  await app.clear(field);
  await app.type(field, "!?");
  await app.waitFor("text:It needs a name with letters or digits.");
  expect(await closed("Add")).toBe(true);
  expect(await changed()).toEqual([]);
  // The one that is there is a press away.
  await app.clear(field);
  await app.type(field, "Smile");
  await app.press("Show it");
  await app.waitFor("id:figure >> label:Sena, smile");
  expect(app.shows(field)).toBe(false);

  await app.press("label:Add an expression");
  await app.type(field, "Half a Grin");
  await app.waitFor("text:Scripts call it half_a_grin.");
  await app.press("role:dialog >> Add");
  await app.waitFor("label:half_a_grin, still to be drawn");
  await pause(app, 300);
  expect(await changed()).toEqual([CARD]);
  const card = await studio.read(CARD);
  expect(card).toContain(`smile: "${SMILE}"`);
  expect(card).toContain("half_a_grin:");
  await app.keyboard.press("Control+z");
  expect(await changed()).toEqual([]);
});

test("an expression cannot be given the name of another", async () => {
  const { app } = studio;
  const rename = async () => {
    await app.press("tired");
    await app.press("label:What to do with tired");
    await app.press("Rename…");
  };
  await rename();
  await app.clear(field);
  await app.type(field, "Worried");
  await app.waitFor("text:Sena has worried already.");
  expect(await closed("Rename")).toBe(true);
  expect(await changed()).toEqual([]);
  // Its own name, written differently, is none of another.
  await app.clear(field);
  await app.type(field, "Tired");
  await app.waitFor("text:Scripts call it tired.");
  await app.clear(field);
  await app.type(field, "Worn out");
  await app.press("role:dialog >> Rename");
  await app.waitFor("label:worn_out");
  expect(await studio.read(CARD)).toContain("worn_out:");
  expect(await studio.read(CARD)).toContain(`smile: "${SMILE}"`);
  await app.keyboard.press("Control+z");
  await app.waitFor("label:tired");
  expect(await changed()).toEqual([]);
});

test("pictures that are dropped together get names of their own, or stay out", async () => {
  const { app, folder } = studio;
  const face = `${PICTURES}/face.png`;
  const files = await drawnAs(`${folder}-art`, { "Smile.png": face, "Shy.png": face, "shy!.png": `${PICTURES}/body.png`, "Bored.png": face });
  const drop = () => app.dropFiles("label:Add an expression", files);
  await drop();
  await app.waitFor("text:The game has “smile” already.");
  await app.waitFor("text:Another of these files is called shy too.");
  await picture(app, "names-batch");
  expect(await changed()).toEqual([]);
  await app.press("role:dialog >> Cancel");
  expect(await changed()).toEqual([]);

  // A name that is taken cannot be typed either.
  await drop();
  const name = "label:Name for Smile.png";
  await app.clear(name);
  await app.type(name, "Tired");
  await app.waitFor("text:Something is called tired already.");
  expect(await closed("Take in")).toBe(true);
  expect(await changed()).toEqual([]);
  await app.clear(name);
  await app.type(name, "Grin");
  await app.press("role:dialog >> Take in");
  await app.waitFor("label:grin");
  await pause(app, 300);
  const all = ["bored", "grin", "shy", "shy_2"].map((key) => `+assets/chars/sena/${key}.png`);
  expect(await changed()).toEqual([...all, CARD].sort());
  expect(await studio.read(CARD)).toContain(`smile: "${SMILE}"`);
  // All of them came at once, and go at once.
  await app.keyboard.press("Control+z");
  await app.waitUntil(() => !app.shows("label:grin"));
  expect(await changed()).toEqual([]);
  await app.keyboard.press("Control+Shift+z");
  await app.waitFor("label:grin");
  expect(await changed()).toEqual([...all, CARD].sort());
});

test("an expression gets another picture only when that is said, with a way back", async () => {
  const { app, folder, read } = studio;
  const [file] = await drawnAs(`${folder}-art`, { "Smile.png": `${PICTURES}/face.png` });
  await app.dropFiles("label:Add an expression", [file!]);
  await app.press("role:dialog >> label:/^What becomes of/ >> Leave out");
  await app.press("role:dialog >> Cancel");
  // The same file on the expression itself is meant for it, and is asked about still.
  await app.dropFiles("label:smile", [file!]);
  await app.waitFor("Another file for smile?");
  await picture(app, "names-replace");
  await app.press("role:dialog >> Cancel");
  expect(await changed()).toEqual([]);
  await app.dropFiles("label:smile", [file!]);
  await app.press("role:dialog >> Replace");
  await app.waitFor("smile was replaced");
  await pause(app, 300);
  const now = await changed();
  expect(now).toContain(CARD);
  expect(await readFile(`${folder}/${/smile: "(.*)"/.exec(await read(CARD))![1]}`)).toEqual(await readFile(`${PICTURES}/face.png`));
  await app.keyboard.press("Control+z");
  expect(await changed()).toEqual([]);
  await app.keyboard.press("Control+Shift+z");
  expect(await changed()).toEqual(now);
  await app.press("Put the old one back");
  expect(await changed()).toEqual([]);
  await app.press("The Midnight Band");
  await app.press("Close the game");
  await app.press("label:Open The Midnight Band");
  await app.waitFor("Look");
  expect(await changed()).toEqual([]);
  expect(await readFile(`${folder}/${SMILE}`)).toEqual(await readFile(`${BAND}/${SMILE}`));
});

test("an outfit is not lost to one that is written like it", async () => {
  const { app, read } = studio;
  const outfits = "label:Outfits";
  const say = async (words: string) => {
    await app.clear(outfits);
    await app.type(outfits, words);
    await app.submit(outfits);
    await app.wait(100);
  };
  await say("coat, uniform");
  expect(await read(CARD)).toContain('outfits: ["coat", "uniform"]');
  const card = await read(CARD);
  await say("coat, Coat");
  await app.waitFor("Two of the names are the same");
  expect(await read(CARD)).toBe(card);
  await say("coat, School Uniform");
  expect(await read(CARD)).toContain('outfits: ["coat", "school_uniform"]');
});
