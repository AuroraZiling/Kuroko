import { mkdir, readdir, readFile, unlink, writeFile } from "fs/promises";
import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, pause, picture, until } from "./game";

const FILE = "scenes/ch01_post_office.scene.md";
const FIRST = "The post office on Lantern Hill closes today. Not for the night. For good.";
const RECOVERED = ".cache/recovered";
const NEWER = "The file was changed again meanwhile. Nothing was written. Look at the newest version before you choose.";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

const bytes = (file: string) => readFile(`${studio.folder}/${file}`, "utf8");
const kept = async () => (await readdir(`${studio.folder}/${RECOVERED}`).catch(() => [] as string[])).sort();

/** The writer adds a word to the first line, and does not leave it. */
async function typing(words = " Mine.") {
  const { app } = studio;
  await app.keyboard.press("mod+shift+b");
  await app.waitUntil(() => !app.shows("id:stage"));
  await app.press(`text:${FIRST}`);
  await app.keyboard.press("End");
  await app.type("label:Scene", words);
}

/** Another program writes the scene, with another word in the first line. */
async function theirs(word: string) {
  const text = (await studio.read(FILE)).replace(/closes [\w ]+\. Not/, `closes ${word}. Not`);
  await studio.write(FILE, text);
  return text;
}

async function openKept() {
  const { app } = studio;
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Kept versions…");
  await app.waitFor("id:kept");
}

test("a conflict is put off, and what is written meanwhile is looked at before it goes", async () => {
  const { app } = studio;
  await typing();
  await theirs("tomorrow");
  await app.waitFor("Compare…");
  await picture(app, "conflict");
  // Nothing is decided in the notice, and nothing is lost by putting it off.
  await app.press("Decide later");
  expect(app.shows("Compare…")).toBe(false);
  expect(await bytes(FILE)).toContain("closes tomorrow");
  await app.press("label:1 file to decide on");
  await app.waitFor("id:comparison");
  await app.waitFor("Another program changed it while you were writing in it, 1 change");
  await app.waitFor("On disk, from the other program");
  await app.waitFor("Yours, not saved yet");
  await picture(app, "comparison");

  const newer = await theirs("on Sunday");
  await app.waitFor(`text:${NEWER}`);
  await picture(app, "comparison-newer");
  expect(app.enabled("role:button[Keep mine]")).toBe(false);
  expect(app.enabled("role:button[Take theirs]")).toBe(false);
  expect(await bytes(FILE)).toBe(newer);
  expect(await kept()).toEqual([]);
  await app.press("Show the newest");
  await app.waitUntil(() => !app.shows(`text:${NEWER}`));

  await app.press("Keep mine");
  await app.waitUntil(() => !app.shows("id:comparison"));
  await until(app, async () => (await bytes(FILE)).includes(`${FIRST} Mine.`));
  const [copy] = await kept();
  expect(await bytes(`${RECOVERED}/${copy}`)).toBe(newer);
  await app.waitFor(`The other version is in ${RECOVERED}/${copy}`);
  expect(app.shows("label:1 file to decide on")).toBe(false);

  // The other one can be looked at from the notice, and nothing is written by that.
  await app.press("Look at the other version");
  await app.waitFor("The kept version");
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("id:comparison"));
  expect(await bytes(FILE)).toContain(`${FIRST} Mine.`);
});

test("theirs is taken, taken back, and mine is put back from what was kept", async () => {
  const { app } = studio;
  await typing();
  const disk = await theirs("tomorrow");
  await app.waitFor("Compare…");
  await app.press("Compare…");
  await app.waitFor("id:comparison");
  await app.press("Take theirs");
  await app.waitUntil(() => !app.shows("id:comparison"));
  await app.waitFor("text:/closes tomorrow/");
  expect(await bytes(FILE)).toBe(disk);
  const [mine] = await kept();
  expect((await bytes(`${RECOVERED}/${mine}`)).replaceAll("\r\n", "\n")).toContain(`${FIRST} Mine.`);

  await app.keyboard.press("mod+z");
  await app.waitFor(`text:${FIRST} Mine.`);
  expect(await studio.read(FILE)).toContain(`${FIRST} Mine.`);
  await app.keyboard.press("mod+shift+z");
  await app.waitFor("text:/closes tomorrow/");
  expect(await bytes(FILE)).toBe(disk);

  // From the list of everything that was kept: each version once, whatever was taken back and done again.
  await openKept();
  await picture(app, "kept");
  expect(await kept()).toHaveLength(2);
  await app.press(`label:/^${FILE.replaceAll("/", "\\/")}, Text/ >> nth=1`);
  await app.waitFor("The kept version");
  await app.waitFor(`text:${RECOVERED}/${mine}`);
  await picture(app, "comparison-kept");
  // Somebody writes before it is put back: that is not lost.
  const newer = await theirs("on Sunday");
  await app.waitFor(`text:${NEWER}`);
  expect(app.enabled("role:button[Put it back]")).toBe(false);
  expect(await bytes(FILE)).toBe(newer);
  await app.press("Show the newest");
  await app.waitUntil(() => !app.shows(`text:${NEWER}`));
  await app.press("Put it back");
  await app.waitUntil(() => !app.shows("id:comparison"));
  await app.waitFor(`text:${FIRST} Mine.`);
  expect(await studio.read(FILE)).toContain(`${FIRST} Mine.`);
  const all = await Promise.all((await kept()).map((name) => bytes(`${RECOVERED}/${name}`)));
  expect(all.includes(newer)).toBe(true);

  // It is so on disk, and not only here.
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("New game");
  expect(await studio.read(FILE)).toContain(`${FIRST} Mine.`);
  await app.press("label:Open The Last Lamp on Lantern Hill");
  await app.waitFor(`text:${FIRST} Mine.`);
});

test("the changes alone say what differs to who does not see it", async () => {
  const { app } = studio;
  await typing();
  await theirs("tomorrow");
  await app.waitFor("Compare…");
  await app.press("Compare…");
  await app.waitFor("id:comparison");
  await app.press("In one column");
  await picture(app, "comparison-column");
  await app.press("Changes only");
  await app.waitFor("id:changes");
  await picture(app, "comparison-list");
  const row = app.accessibility("label:/^Change 1 of 1, line/")!;
  expect(row.name.split("\n").slice(1)).toEqual([
    `On disk, from the other program: ${FIRST.replace("today", "tomorrow")}`,
    `Yours, not saved yet: ${FIRST} Mine.`,
  ]);
  await app.press("label:The next change");
  await app.waitFor("1 of 1");
  // Closed without a choice nothing is decided, and the notice is there.
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("id:comparison"));
  await app.waitFor("Compare…");
  expect(await kept()).toEqual([]);
});

test("a version that is no game is named, and other drafts stay", async () => {
  const { app } = studio;
  await typing();
  const project = JSON.parse(await bytes("kuroko.json"));
  await studio.write("kuroko.json", '{ "schema_version": 1,');
  // Nobody was writing in it: the last game that could be read stays.
  await app.waitFor("text:/The files do not make a game right now/");
  expect(app.shows(`text:${FIRST} Mine.`)).toBe(true);
  expect(app.shows("The Last Lamp on Lantern Hill")).toBe(true);
  await studio.write("kuroko.json", JSON.stringify({ ...project, title: "Another Hill" }, null, 2));
  await app.waitFor("Another Hill");
  expect(app.shows("text:/The files do not make a game right now/")).toBe(false);
  expect(app.shows(`text:${FIRST} Mine.`)).toBe(true);
  expect(app.shows("Compare…")).toBe(false);

  // A scene that says nonsense is one of two versions, with what is wrong with it.
  await studio.write(FILE, "## start\n\n@goto nowhere\n");
  await app.waitFor("Compare…");
  await app.press("Compare…");
  await app.waitFor("id:comparison");
  await app.waitFor("text:/^\\d+ problems?, line \\d+: /");
  await picture(app, "comparison-malformed");
  await app.press("id:comparison >> Decide later");
  await app.waitUntil(() => !app.shows("id:comparison"));
  expect(app.shows(`text:${FIRST} Mine.`)).toBe(true);
});

test("a file that was deleted is written again", async () => {
  const { app } = studio;
  await typing();
  await unlink(`${studio.folder}/${FILE}`);
  await app.waitFor("Compare…");
  await app.press("Compare…");
  await app.waitFor("The other program deleted the file.");
  await app.waitFor("Writes the file again, with what you wrote.");
  await app.press("Keep mine");
  await app.waitUntil(() => !app.shows("id:comparison"));
  expect(await studio.read(FILE)).toContain(`${FIRST} Mine.`);
  expect(await kept()).toEqual([]);
});

test("a picture that was kept is put back beside the one of now", async () => {
  const { app } = studio;
  const [place, other] = ["assets/bg/hill.png", "assets/bg/title.png"];
  const [before, after] = [await readFile(`${studio.folder}/${place}`), await readFile(`${studio.folder}/${other}`)];
  await openKept();
  await app.waitFor("Nothing was kept yet");
  await app.keyboard.press("Escape");
  await app.waitUntil(() => !app.shows("id:kept"));
  // As a replacement leaves it, one of before its file was written down.
  await mkdir(`${studio.folder}/${RECOVERED}`, { recursive: true });
  await writeFile(`${studio.folder}/${RECOVERED}/1700000000000-assets_bg_hill.png`, before);
  await writeFile(`${studio.folder}/${place}`, after);
  await pause(app, 500);
  await openKept();
  await app.press("label:/^assets\\/bg\\/hill\\.png, Picture/");
  await app.waitFor("The kept version");
  await pause(app, 300);
  await picture(app, "comparison-picture");
  await app.press("Put it back");
  await app.waitUntil(() => !app.shows("id:comparison"));
  const same = async (name: string, content: Uint8Array) => {
    const there = await readFile(`${studio.folder}/${name}`);
    return there.length === content.length && there.every((byte, at) => byte === content[at]);
  };
  expect(await same(place, before)).toBe(true);
  const names = await kept();
  expect(names).toHaveLength(2);
  expect(await same(`${RECOVERED}/${names.at(-1)}`, after)).toBe(true);
});

test("a game with a conflict is not closed without a word", async () => {
  const { app } = studio;
  await typing();
  const disk = await theirs("tomorrow");
  await app.waitFor("Compare…");
  await app.press("Decide later");
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  // The writer had put it off, and is told of it again.
  await app.waitFor("Close without your last changes?");
  await app.press("Cancel");
  await app.waitFor("Compare…");
  expect(app.shows(`text:${FIRST} Mine.`)).toBe(true);
  expect(await bytes(FILE)).toBe(disk);
  // What would write over the file waits for the decision, and says so.
  await app.press("Decide later");
  await app.keyboard.press("mod+s");
  await app.waitFor("Compare…");
});
