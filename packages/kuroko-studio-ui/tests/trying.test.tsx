import { afterEach, expect, test } from "nsh/test";

import { contents, openBand, type Opened, openStudio, picture, until } from "./game";

// What a line shows or plays is looked at and listened to where it stands. The line is written by its own controls only.

let studio: Opened;
afterEach(() => studio.end());

const reduced = { reducedMotion: true };
const EARLY = "text:/^You're early/";

/** Whether something can be heard here at all. */
const silent = async () => {
  await until(studio.app, () => studio.app.shows("id:heard") || studio.app.shows("It cannot be heard"));
  return studio.app.shows("It cannot be heard");
};

test("a voiced line is heard where it is written, and ended where its form is", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await app.waitFor(EARLY);
  const before = await contents(studio.folder);
  // Its own voice, and not the one that is called as the line is.
  await app.press("label:Listen to sena 001 >> nth=0");
  if (await silent()) return console.log("not tested without a sound device: the voice of a line");
  await app.waitFor("id:heard >> text:sena 001");
  await picture(app, "trying-voice");
  // The words are where the caret goes, as before.
  await app.press(EARLY);
  await app.waitFor("label:Speaker");
  expect(app.count("label:Stop sena 001")).toBeGreaterThan(1);
  await app.press(`label:Stop sena 001 >> nth=${app.count("label:Stop sena 001") - 1}`);
  await app.waitUntil(() => !app.shows("id:heard"));
  expect(app.shows("assets/audio/voice/sena_001.ogg")).toBe(true);
  // The keyboard hears it from within the words.
  await app.press(EARLY);
  await app.keyboard.press("alt+enter");
  await app.waitFor("id:heard >> text:sena 001");
  await app.keyboard.press("alt+enter");
  await app.waitUntil(() => !app.shows("id:heard"));
  // There is nothing to take back, and nothing to save.
  await app.keyboard.press("control+z");
  await app.wait(700);
  expect(await contents(studio.folder)).toEqual(before);
});

test("music is heard at its line with the loop that is written there, and an effect once more", async () => {
  studio = await openStudio(reduced);
  const { app } = studio;
  await app.waitFor("label:Listen to evening");
  const before = await contents(studio.folder);
  await app.press("label:Listen to evening");
  if (await silent()) return console.log("not tested without a sound device: the music of a card");
  await app.waitFor("label:Repeats from 0:28.5 to 0:51.4");
  // Nothing opened, and nothing was chosen.
  expect(app.shows("id:form-beside")).toBe(false);
  await app.press("label:Stop evening");
  await app.waitUntil(() => !app.shows("id:heard"));
  await app.press("label:Listen to door >> nth=0");
  await app.waitFor("id:heard >> text:door");
  await app.press("label:Listen to door >> nth=0");
  await app.waitFor("id:heard >> text:door");
  expect(await contents(studio.folder)).toEqual(before);
});

test("the picture of a card is looked at with the others, and exchanged there alone", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await app.waitFor("label:Preview studio clear >> nth=0");
  const before = await contents(studio.folder);
  const script = await studio.read("scenes/night1.scene.md");
  await app.press("label:Preview studio clear >> nth=0");
  await app.waitFor("id:viewer");
  expect(app.shows("id:viewer >> text:It is at this line already")).toBe(true);
  expect(app.shows("id:viewer >> text:6 of 10")).toBe(true);
  await app.press("label:The next one");
  await app.waitFor("id:viewer >> text:studio dark");
  // What was said about the other picture goes with it, and that is said first.
  await app.waitFor("id:viewer >> text:Instead of “studio clear”. Reset: Description");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:viewer"));
  expect(await contents(studio.folder)).toEqual(before);
  // The keyboard gets there from the card.
  await app.press("label:Background: studio clear >> nth=0");
  await app.keyboard.press("alt+enter");
  await app.waitFor("id:viewer");
  await app.press("label:The next one");
  await app.waitFor("id:viewer >> text:studio dark");
  await app.press("Replace this one");
  await app.waitUntil(() => !app.shows("id:viewer"));
  await app.keyboard.press("control+s");
  await until(app, async () => (await studio.read("scenes/night1.scene.md")) !== script);
  const [was, is] = [script.split("\n"), (await studio.read("scenes/night1.scene.md")).split("\n")];
  const changed = is.flatMap((line, index) => (line === was[index] ? [] : [line.trim()]));
  expect(changed).toEqual(["@bg studio_dark transition=dissolve(1s) wait"]);
  await app.keyboard.press("control+z");
  await app.keyboard.press("control+s");
  await until(app, async () => (await studio.read("scenes/night1.scene.md")) === script);
});

test("somebody who comes in is looked at whole, with another expression, and leads to their card", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  const script = await studio.read("scenes/night1.scene.md");
  await app.waitFor("label:/^Preview Sena/ >> nth=0");
  await app.press("label:/^Preview Sena/ >> nth=0");
  await app.waitFor("id:viewer");
  await app.press("id:viewer >> label:worried");
  await app.waitFor("id:viewer >> text:/^Instead of/");
  expect(await studio.read("scenes/night1.scene.md")).toBe(script);
  await app.press("id:viewer >> Open Sena's card");
  await app.waitUntil(() => !app.shows("id:viewer"));
  await app.waitFor("label:Name");
  expect(await studio.read("scenes/night1.scene.md")).toBe(script);
});

test("what a field offers is looked at and heard before one of it is chosen", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await app.waitFor(EARLY);
  const before = await contents(studio.folder);
  await app.press(EARLY);
  await app.press("label:Voice");
  await app.type("label:Voice", "sena_00");
  await app.waitUntil(() => app.count("label:Listen to sena 003") > 1);
  await app.press(`label:Listen to sena 003 >> nth=${app.count("label:Listen to sena 003") - 1}`);
  if (!(await silent())) await app.waitFor("id:heard >> text:sena 003");
  await app.wait(700);
  expect(await contents(studio.folder)).toEqual(before);
});
