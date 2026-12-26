import { mkdir } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";

import { contents, leadTo, openBible, openEmpty, type Opened, openStudio, picture, said } from "./game";

// A text that was written elsewhere becomes lines of the script: what is unclear is asked, nothing is written before the
// writer says so, and one step takes all of it back.

const FILE = "scenes/ch01.scene.md";
const DRAFT = `The last train had gone.

小雨：你来了。
Rin: You came. (She does not look up.)
Rin（笑）：もう遅いよ。

R: Is there tea?

There was one rule: never wait after midnight.`;

let studio: Opened;
afterEach(() => studio.end());

/** The whole script as it is on disk, everything saved. */
async function saved(file = FILE) {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(file);
}

const lineOf = (text: string) => studio.app.press(`text:${text}`);

/** Opens what the clipboard would become. */
async function paste() {
  await studio.app.keyboard.press("mod+shift+v");
  await studio.app.waitFor("role:dialog[Paste as dialogue]");
}

/** Says who a name is. */
async function is(name: string, who: string) {
  await studio.app.press(`label:Who “${name}” is`);
  await studio.app.press(`role:option[${who}]`);
}

test("a manuscript in three languages becomes a scene that can be played", async () => {
  studio = await openEmpty({ reducedMotion: true, clipboard: DRAFT });
  const { app, folder } = studio;
  await app.waitFor("label:Scene");
  await lineOf("Something happens here.");
  const before = await saved();
  const files = await contents(folder);

  // To look at it and call it off leaves no trace.
  await paste();
  await picture(app, "paste");
  await app.press("Cancel");
  expect(await saved()).toBe(before);
  expect(await contents(folder)).toEqual(files);

  await paste();
  const names = app.texts("role:dialog[Paste as dialogue]");
  expect(names.some((words) => words.includes("2 names are not clear"))).toBe(true);
  expect(names.join()).toContain("There was one rule: never wait after midnight.");
  // Who has spoken twice is somebody. A name that is there once may be none: the writer says.
  await is("小雨", "Somebody new");
  await is("R", "Nobody: keep the words");
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(400);
  const written = await saved();
  expect(written).toContain("Something happens here.\n\nThe last train had gone.\n\n**小雨**: 你来了。\n\n**Rin**: You came. (She does not look up.)\n\n**Rin**: （笑） もう遅いよ。\n\nR: Is there tea?\n\nThere was one rule: never wait after midnight.\n");
  expect(Object.keys(await contents(folder)).filter((file) => file.startsWith("characters/")).length).toBe(2);

  // One step takes the lines and the characters back, and one brings both again.
  await app.keyboard.press("mod+z");
  await app.wait(400);
  expect(await saved()).toBe(before);
  expect(Object.keys(await contents(folder)).filter((file) => file.startsWith("characters/"))).toEqual([]);
  await app.keyboard.press("mod+shift+z");
  await app.wait(400);
  expect(await saved()).toBe(written);
  expect(Object.keys(await contents(folder)).filter((file) => file.startsWith("characters/")).length).toBe(2);
});

test("the pasted scene gets a choice of two ways, and each of them is played", async () => {
  studio = await openEmpty({ reducedMotion: true, clipboard: DRAFT });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await lineOf("Something happens here.");
  await paste();
  await is("小雨", "Somebody new");
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(400);
  await app.press("text:/^There was one rule/");
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/choice");
  await app.waitFor("label:What to write");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "Wait with them");
  await app.press("label:/^What the option does/ >> nth=1");
  await app.type("label:Scene", "Walk home");
  // Each way is a part of its own, with a line in it.
  const leads = async (option: string, line: string) => {
    await app.press(`text:${option} >> nth=0`);
    await app.waitFor(`Option: ${option}`);
    await app.press("label:Leads to");
    await app.press("A new part");
    await app.wait(300);
    await app.press(`label:/^${option}, /`);
    await app.wait(300);
    await app.keyboard.press("End");
    await app.keyboard.press("Enter");
    await app.type("label:Scene", line);
    await app.wait(200);
  };
  await leads("Wait with them", "They wait, and the rain stops.");
  await leads("Walk home", "It is a long way in the rain.");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/ending");
  await app.waitFor("label:What to write");
  await app.keyboard.press("Enter");
  const written = await saved();
  expect(written).toMatch(/- Wait with them -> @jump #\w+\n- Walk home -> @jump #\w+\n/);
  expect(app.shows("No problems")).toBe(true);
  // It is played from its first line, with nothing drawn and nothing recorded.
  const play = async (option: string, line: string) => {
    await app.press("label:Chapter 1, 11 lines, The story starts here").catch(() => {});
    await lineOf("Something happens here.");
    await app.waitUntil(() => said(app).includes("Something happens here."));
    await leadTo(app, "never wait after midnight");
    await leadTo(app, option);
    if (option === "Walk home") await picture(app, "pasted-choice");
    await app.press(`id:stage >> role:button[${option}]`);
    await app.waitUntil(() => said(app).includes(line));
  };
  await play("Wait with them", "They wait, and the rain stops.");
  await play("Walk home", "It is a long way in the rain.");
});

test("the same goes for the source, and for a text that is script already", async () => {
  const text = "**Haru** (laugh): Late again. <!-- @id taken -->\n\nRin: *Never* {w}again.\n\n@fancy thing=1\n\nHaru: Hm.";
  studio = await openStudio({ reducedMotion: true, clipboard: text });
  const { app } = studio;
  const file = "scenes/ch01_post_office.scene.md";
  await app.waitFor("label:Scene");
  await app.press("text:Haru, sit down. We'll do the shelves.");
  const before = await saved(file);
  await paste();
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(400);
  const visual = await saved(file);
  expect(visual).toContain("**Haru** (laugh): Late again. <!-- @id taken -->\n\n**Rin**: *Never* {w}again.\n\n@fancy thing=1\n\n**Haru**: Hm.\n");
  await app.keyboard.press("mod+z");
  await app.wait(300);
  expect(await saved(file)).toBe(before);
  await app.press("Source");
  await app.wait(300);
  await paste();
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(400);
  expect(await saved(file)).toBe(visual);
  await app.keyboard.press("mod+z");
  await app.wait(400);
  expect(await saved(file)).toBe(before);
});

test("lines that are there are given to somebody together, or become a choice", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  const file = "scenes/ch01_post_office.scene.md";
  await app.waitFor("label:Scene");
  await app.press("text:Haru, sit down. We'll do the shelves.");
  await app.keyboard.press("End");
  for (const words of ["One.", "Two."]) {
    await app.keyboard.press("Enter");
    await app.type("label:Scene", words);
  }
  const before = await saved(file);
  await app.keyboard.press("Home");
  await app.keyboard.press("shift+ArrowUp");
  await app.wait(100);
  await app.press("2 lines");
  await app.press("Said by");
  await app.press("role:menuitemcheckbox[Haru]");
  await app.wait(200);
  expect(await saved(file)).toContain("**Haru**: One.\n\n**Haru**: Two.\n");
  await app.keyboard.press("mod+z");
  await app.wait(200);
  expect(await saved(file)).toBe(before);
  await app.press("2 lines");
  await app.press("Make them the options of a choice…");
  await app.waitFor("role:dialog[Make these lines something else]");
  await picture(app, "convert");
  await app.press("Change the lines");
  await app.wait(200);
  expect(await saved(file)).toMatch(/@choice\n- One\.( ->)?\n- Two\.( ->)?\n/);
  await app.keyboard.press("mod+z");
  await app.wait(200);
  expect(await saved(file)).toBe(before);
});

test("ordinary paste keeps every letter, and says once what else there is", async () => {
  studio = await openEmpty({ reducedMotion: true });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await lineOf("Something happens here.");
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
  await app.paste("label:Scene", { text: "Rin: You came.\nRin: At last." });
  const HINT = "Some of these lines seem to say who speaks";
  await app.waitFor(HINT);
  expect(await saved()).toContain("\n\nRin: You came.\nRin: At last.\n");
  expect(await saved()).not.toContain("**Rin**");
  await app.press("label:/^(Close|Dismiss)/").catch(() => {});
  await app.waitUntil(() => !app.shows(HINT), { timeout: 20000 });
  await app.keyboard.press("Enter");
  await app.paste("label:Scene", { text: "Rin: Again.\nRin: And again." });
  await app.wait(300);
  expect(app.shows(HINT)).toBe(false);
});

test("a line has an identity of its own, and one that is in the game already is not written twice", async () => {
  const clipboard = "<!-- @id one -->\n**Rin**: One.\n\n<!-- @id one -->\n**Rin**: Two.\n\n<!-- @id hill -->\n**Rin**: Three.";
  studio = await openStudio({ reducedMotion: true, clipboard });
  const { app } = studio;
  const file = "scenes/ch01_post_office.scene.md";
  const other = "scenes/ch02_hill.scene.md";
  await app.waitFor("label:Scene");
  const scenes = Object.keys(await contents(`${studio.folder}/scenes`));
  const second = `scenes/${scenes.find((name) => !file.endsWith(name)) ?? other}`;
  await studio.write(second, `${(await studio.read(second)).trimEnd()}\n\n<!-- @id hill -->\nThe lamp.\n`);
  await app.wait(500);
  await app.press("text:Haru, sit down. We'll do the shelves.");
  await paste();
  await app.waitFor("role:dialog[Paste as dialogue] >> text:/^In the game already/");
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(400);
  const written = await saved(file);
  expect(written).toContain("<!-- @id one -->\n**Rin**: One.\n");
  expect(written.split("@id one ").length).toBe(2);
  expect(written.includes("@id hill")).toBe(false);
});

test("another program changes the scene while the writer decides", async () => {
  studio = await openEmpty({ reducedMotion: true, clipboard: DRAFT });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await lineOf("Something happens here.");
  await paste();
  await studio.write(FILE, (await studio.read(FILE)).replace("## start\n", "## start\n\nWritten by somebody else.\n"));
  await app.wait(700);
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(500);
  const now = await saved();
  // What they wrote is there. The lines are below the one they were meant for, or nowhere.
  expect(now).toContain("Written by somebody else.\n");
  expect(now).toMatch(/Something happens here\.\n\nThe last train had gone\./);
});

test("a day of writing: found, heard, kept, said, pasted and opened again", async () => {
  studio = await openStudio({ reducedMotion: true, clipboard: "Haru: Late again.\nHaru: As ever." });
  const { app } = studio;
  const file = "scenes/ch01_post_office.scene.md";
  await app.waitFor("label:Scene");
  await mkdir(`${studio.folder}/world`, { recursive: true });
  await studio.write("world/hill.md", "---\ntitle: The hill\n---\n\n# The hill\n\nIt is steep.\n");
  await app.press("text:/^Forty years/");
  await app.keyboard.press("End");
  await app.type("label:Scene", " So.");
  // Found and heard, without leaving the line.
  await app.keyboard.press("mod+k");
  await app.type("role:dialog >> label:Find anything", "evening");
  await app.waitFor("role:dialog >> label:What was found");
  await app.keyboard.press("alt+enter");
  await app.keyboard.press("Escape");
  if (app.shows("role:dialog >> label:Find anything")) await app.keyboard.press("Escape");
  await app.type("label:Scene", " Yes.");
  // A note that stays there.
  await openBible(app, "Notes");
  await app.rightClick("label:/^The hill/");
  await app.press("Keep beside the script");
  // A variable from the Bible is said in the line.
  await openBible(app, "Variables");
  await app.press("label:/^player\\.name, /");
  await app.press("role:dialog >> role:button[Say its value in this line]");
  await app.waitFor("label:Beside the script >> text:It is steep.");
  await app.wait(300);
  const before = await saved(file);
  expect(before).toContain("That seems fair. So. Yes.{{player.name}}\n");
  // Pasted, and taken back.
  await paste();
  await app.press("role:dialog[Paste as dialogue] >> role:button[Paste]");
  await app.wait(400);
  expect(await saved(file)).toContain("{{player.name}}\n\n**Haru**: Late again.\n\n**Haru**: As ever.\n");
  await app.keyboard.press("mod+z");
  await app.wait(400);
  expect(await saved(file)).toBe(before);
  // The next day begins in that line.
  await app.press("The Last Lamp on Lantern Hill >> nth=0");
  await app.press("Close the game");
  await app.press("label:/^Open ?.*Hill$/");
  await app.waitFor("label:Beside the script >> text:It is steep.");
  await app.wait(500);
  await app.type("label:Scene", " Still here.");
  expect(await saved(file)).toBe(before.replace("Yes.{{player.name}}", "Yes.{{player.name}} Still here."));
});
