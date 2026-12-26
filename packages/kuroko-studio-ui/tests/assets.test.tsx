import { readFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { BAND, clear, contents, drawnAs, openBand, openBible, type Opened, openStudio, picture, until } from "./game";

// The lists of the library say one thing: what is seen, counted, chosen and acted on is the same. What becomes of a file
// for the whole game is said first, done at once, and can be taken back.

let studio: Opened;
afterEach(async () => {
  await clear(`${studio.folder}-art`).catch(() => {});
  await studio.end();
});

const reduced = { reducedMotion: true };

test("what is not listed any more is not chosen, and nothing takes its place", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await openBible(app, "Pictures");
  await app.press("label:mast rain");
  await app.waitFor("id:closely >> text:mast rain");
  await app.type("label:Find a file", "studio");
  await app.waitUntil(() => !app.shows("label:mast rain"));
  // Neither its details nor a button about it are left.
  expect(app.shows("id:closely >> text:mast rain")).toBe(false);
  expect(app.count("text:/^(Insert|Replace)$/")).toBe(0);
  expect(app.shows("label:studio rain")).toBe(true);
  await app.clear("label:Find a file");
  await app.waitFor("label:mast rain");
  expect(app.shows("id:closely >> text:mast rain")).toBe(false);
});

test("a movement that is found is something found", async () => {
  studio = await openStudio(reduced);
  const { app } = studio;
  await openBible(app, "Pictures");
  await app.press("label:New movement");
  await app.type("label:Title", "Small nod");
  await app.press("Create");
  await app.waitFor("id:timeline");
  await app.press("Bible");
  await app.type("label:Find a file", "small nod");
  await app.waitFor("label:small nod");
  expect(app.shows("Backgrounds")).toBe(false);
  expect(app.shows("Nothing is called that.")).toBe(false);
  await app.clear("label:Find a file");
  await app.type("label:Find a file", "no such thing");
  await app.waitFor("Nothing is called that.");
  expect(app.shows("Movements")).toBe(false);
});

test("the list is narrowed to what is used, unused, missing, pinned or put in lately", async () => {
  studio = await openStudio(reduced);
  const { app } = studio;
  await openBible(app, "Pictures");
  const narrow = async (to: string) => {
    await app.press("label:What is listed, and how");
    await app.waitFor("By file format");
    // What is listed can say the same words. The menu is over it.
    await app.press(`text:${to} >> nth=${app.count(`text:${to}`) - 1}`);
    await app.waitUntil(() => !app.shows("By file format"));
  };
  await narrow("Still to be made");
  await app.waitFor("label:post office, still to be made");
  expect(app.shows("label:hill")).toBe(false);
  await narrow("Used nowhere");
  await app.waitUntil(() => !app.shows("label:post office, still to be made"));
  await app.press("label:Used nowhere. Show everything");
  await app.waitFor("label:hill");
  // Pinned ones stay so when the game is opened again; they are this computer's, and not the game's.
  const before = await contents(studio.folder);
  await app.rightClick("label:hill");
  await app.press("text:Pin it");
  await narrow("Pinned");
  await app.waitUntil(() => !app.shows("label:title"));
  expect(app.shows("label:hill")).toBe(true);
  await narrow("Put in lately");
  await app.waitFor("Nothing here is like that.");
  // Looking is not using.
  await narrow("Everything");
  await app.press("label:hill");
  await narrow("Put in lately");
  await app.waitFor("Nothing here is like that.");
  expect(await contents(studio.folder)).toEqual(before);
  await narrow("Everything");
  await app.press("label:What is listed, and how");
  await app.press("text:A line for each");
  await app.waitFor("label:/^hill, Used at .*, PNG$/");
  await picture(app, "assets-lines");
});
