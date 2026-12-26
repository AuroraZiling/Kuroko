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

test("several are chosen and taken out in one step", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await openBible(app, "Pictures");
  const before = await contents(studio.folder);
  await app.press("label:archive");
  await app.waitFor("id:closely >> text:archive");
  await app.keyboard.down("control");
  await app.press("label:mast rain");
  await app.keyboard.up("control");
  await app.waitFor("2 are chosen");
  // With two of them nobody can tell which one is meant.
  expect(app.shows("id:closely >> text:archive")).toBe(false);
  await app.press("label:What to do with them");
  await app.press("text:Remove them…");
  await app.waitFor("Remove 2 files?");
  await app.waitFor("text:/ places show a placeholder/");
  await picture(app, "assets-remove");
  await app.press("role:dialog >> Remove");
  await app.waitFor("2 files were removed");
  const gone = await contents(studio.folder);
  expect(Object.keys(before).filter((file) => !(file in gone))).toEqual(["assets/bg/archive.png", "assets/bg/mast_rain.png"]);
  await app.press("Put them back");
  await app.waitFor("label:archive");
  expect(await contents(studio.folder)).toEqual(before);
});

test("another name goes to every place that has the old one, and back", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await openBible(app, "Pictures");
  const before = await contents(studio.folder);
  await app.rightClick("label:studio rain");
  await app.press("text:/^Find where it is used/");
  await app.waitFor("Where studio rain is used");
  await picture(app, "assets-uses");
  await app.press("Close");
  await app.rightClick("label:studio rain");
  await app.press("text:Rename…");
  await app.waitFor("text:/^The name is changed at these /");
  await app.clear("role:dialog >> label:Name");
  // One that is there is not taken.
  await app.type("role:dialog >> label:Name", "archive");
  await app.waitFor("Something is called archive already.");
  await app.clear("role:dialog >> label:Name");
  await app.type("role:dialog >> label:Name", "Studio in the rain");
  await app.waitFor("Scripts call it studio_in_the_rain.");
  await picture(app, "assets-rename");
  await app.press("role:dialog >> Rename");
  await app.waitFor("studio rain is called studio in the rain now");
  await app.waitFor("label:studio in the rain");
  const after = await contents(studio.folder);
  const changed = Object.keys(after).filter((file) => after[file] !== before[file]);
  expect(changed).toContain("assets/bg/studio_in_the_rain.png");
  expect(changed.filter((file) => file.startsWith("scenes/")).length).toBeGreaterThan(1);
  for (const file of changed.filter((file) => file.endsWith(".scene.md"))) {
    const [old, now] = [await readFile(`${BAND}/${file}`, "utf8"), await studio.read(file)];
    // Nothing but the name is another.
    expect(now).toBe(old.replaceAll(/@bg studio_rain\b/g, "@bg studio_in_the_rain"));
  }
  expect(after["assets/bg/studio_in_the_rain.png"]).toBe(before["assets/bg/studio_rain.png"]);
  await app.keyboard.press("control+z");
  await app.waitFor("label:studio rain");
  expect(await contents(studio.folder)).toEqual(before);
  await app.keyboard.press("control+y");
  await app.waitFor("label:studio in the rain");
  expect(await contents(studio.folder)).toEqual(after);
});

test("one use of a picture is changed alone, and its file for all of them", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await app.waitFor("text:/^The room at the top/");
  await app.press("text:/^The room at the top/");
  await app.wait(300);
  const before = await contents(studio.folder);
  await app.press("Assets");
  // This line has another picture from now on; the file of the old one is as it was.
  await app.hover("label:archive");
  await app.press("label:/^Replace\\. Instead of /");
  await app.keyboard.press("control+s");
  await until(app, async () => (await studio.read("scenes/night1.scene.md")).includes("@bg archive"));
  const one = await contents(studio.folder);
  expect(Object.keys(one).filter((file) => one[file] !== before[file])).toEqual(["scenes/night1.scene.md"]);
  // The file itself is another for everybody.
  const [file] = await drawnAs(`${studio.folder}-art`, { "archive.png": `${BAND}/assets/bg/title.png` });
  // It is on the shelf, and named in the script beside it: the first is the one on the shelf.
  await app.dropFiles("label:/^archive/ >> nth=0", [file!]);
  await app.waitFor("role:dialog >> text:/It is used at /");
  await picture(app, "assets-over");
  await app.press("role:dialog >> Replace");
  await app.waitFor("archive was replaced");
  const all = await contents(studio.folder);
  expect(Object.keys(all).filter((file) => all[file] !== one[file])).toEqual(["assets/bg/archive.png"]);
  await app.press("Put the old one back");
  await until(app, async () => (await contents(studio.folder))["assets/bg/archive.png"] === one["assets/bg/archive.png"]);
  expect(await contents(studio.folder)).toEqual(one);
});

test("what others write while a name is given is renamed with the rest, and stays when that is taken back", async () => {
  studio = await openBand(reduced);
  const { app, folder } = studio;
  const [scene, other] = ["scenes/night2.scene.md", "scenes/sena.scene.md"];
  await openBible(app, "Pictures");
  await app.rightClick("label:studio rain");
  await app.press("text:Rename…");
  await app.clear("role:dialog >> label:Name");
  await app.type("role:dialog >> label:Name", "wet studio");
  // The dialog is open and knows nothing of this place yet.
  await studio.write(other, `${(await studio.read(other)).trimEnd()}\n\n@bg studio_rain\n`);
  await app.press("role:dialog >> Rename");
  await app.waitFor("label:wet studio");
  expect(app.shows("Changed in 3 files")).toBe(true);
  expect(await studio.read(other)).toContain("\n\n@bg wet_studio\n");
  // Nothing is changed of what somebody wrote after it: the whole step is refused, or the words are there still.
  const written = `${(await studio.read(scene)).trimEnd()}\n\nSomebody else was here.\n`;
  await studio.write(scene, written);
  await app.keyboard.press("control+z");
  await app.waitFor("It was not taken back");
  expect(await studio.read(scene)).toBe(written);
  // Every place still comes to a file: never one half of the names.
  expect(Object.keys(await contents(folder)).filter((file) => /studio_rain|wet_studio/.test(file))).toEqual(["assets/bg/wet_studio.png"]);
  for (const file of [scene, other]) expect(await studio.read(file)).not.toContain("studio_rain");

  // It is what the game has when it is opened again.
  const before = await contents(folder);
  await app.press("The Midnight Band >> nth=0");
  await app.press("Close the game");
  await app.press("label:Open The Midnight Band");
  await app.waitFor("label:Scene");
  await openBible(app, "Pictures");
  await app.waitFor("label:wet studio");
  expect(await contents(folder)).toEqual(before);
});
