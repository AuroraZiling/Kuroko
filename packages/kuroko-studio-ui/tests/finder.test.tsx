import { afterEach, expect, test } from "nsh/test";

import { TABLES } from "../src/words";
import { clear, contents, copied, openBand, openBible, type Opened, openStudio, picture, STARTER, until, windowed } from "./game";

let studio: Opened;
afterEach(() => studio.end());

const FIELD = "role:dialog >> label:Find anything";
const FOUND = "role:dialog >> label:What was found >> text:/\\S/";
const rows = () => studio.app.texts(FOUND);
/** Looks for something: in place of what was looked for before. */
async function find(query: string): Promise<void> {
  const { app } = studio;
  if (!app.shows(FIELD)) await app.keyboard.press("mod+k");
  await app.waitFor(FIELD);
  await app.clear(FIELD);
  await app.type(FIELD, query);
  await app.wait(100);
}
/** Closes the game, which lets go of the index of its words. */
async function leave(title: string, close = "Close the game"): Promise<void> {
  await studio.app.press(`${title} >> nth=0`);
  await studio.app.press(close);
  await studio.app.waitUntil(() => !studio.app.shows("role:tab"));
}
const place = () => studio.app.texts().find((words) => / · Beat \d+$/.test(words)) ?? "";

test("an asset is found by its name, seen, and its use is a jump there and back", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app, folder } = studio;
  await app.waitFor("label:Scene");
  await app.wait(300);
  const before = await contents(folder);
  const from = place();
  for (const query of ["mast_night", "mast night", "Mast Night"]) {
    await find(query);
    await app.waitUntil(() => rows().includes("mast night"));
    expect(rows()).toContain("Where mast night is used");
  }
  await picture(app, "finder-asset");
  // Looking at it leads nowhere.
  await app.keyboard.press("alt+enter");
  await app.waitFor("label:mast night, large");
  await app.keyboard.press("Escape");
  await app.waitFor(FIELD);
  expect(app.value(FIELD)).toBe("Mast Night");
  expect(place()).toBe(from);
  // Its use is a place of the script.
  await app.keyboard.press("ArrowDown");
  await app.keyboard.press("Enter");
  await app.waitUntil(() => !app.shows(FIELD) && place().startsWith("sena"));
  await app.waitFor("label:/^Background: mast night/");
  await app.keyboard.press("alt+left");
  await app.waitUntil(() => place() === from);
  // The results are there as they were left.
  await app.keyboard.press("mod+k");
  await app.waitFor(FIELD);
  expect(app.value(FIELD)).toBe("Mast Night");
  await app.keyboard.press("Enter");
  await app.waitUntil(() => place().startsWith("sena"));
  // The thing itself is where the pictures are, with all that is known of it.
  await find("mast_night");
  await app.keyboard.press("Enter");
  await app.waitFor("id:closely");
  expect(app.texts("id:closely").join()).toContain("assets/bg/mast_night.png");
  expect(await contents(folder)).toEqual(before);
  await leave("The Midnight Band");
});

test("what was found is gone through one after the other, as it is by now", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("text:/^Forty years/");
  // Not saved, and found.
  await app.type("label:Scene", " A lamp for the lamplighter.");
  await find("lamplighter");
  expect(rows().some((words) => words.includes("A lamp for the lamplighter."))).toBe(true);
  await find("letter");
  const all = rows().filter((words) => /letter/i.test(words)).length;
  expect(all > 2).toBe(true);
  await app.keyboard.press("Enter");
  const strip = () => app.texts().find((words) => words.startsWith("“letter” · ")) ?? "";
  await app.waitUntil(() => strip().startsWith("“letter” · 1 of "));
  await app.keyboard.press("f4");
  await app.waitUntil(() => strip().startsWith("“letter” · 2 of "));
  await app.keyboard.press("shift+f4");
  await app.waitUntil(() => strip().startsWith("“letter” · 1 of "));
  expect(app.accessibility("label:The one before of what was found")!.disabled).toBe(true);
  await picture(app, "finder-strip");
  await app.press("label:/^“letter” · /");
  await app.waitFor(FIELD);
  expect(app.value(FIELD)).toBe("letter");
  await app.keyboard.press("Escape");
  await app.press("label:Look for nothing any more");
  expect(strip()).toBe("");
  await leave("The Last Lamp on Lantern Hill");
});

test("a sign says what kind of thing is meant", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await app.keyboard.press("mod+k");
  await app.waitFor("Only one kind of thing");
  await picture(app, "finder-empty");
  await app.keyboard.press("Enter");
  expect(app.value(FIELD)).toBe("@");
  await app.waitUntil(() => rows().includes("Sena") && !rows().includes("Script"));
  await find("@Sena");
  expect(rows().slice(0, 2)).toEqual(["Cast", "Sena"]);
  // The rest of a long group is one press away.
  const lines = () => rows().filter((words) => /^Sena · scenes/.test(words)).length;
  expect(lines()).toBe(8);
  await picture(app, "finder-somebody");
  await app.press("text:/^Show all \\d+$/");
  await app.waitUntil(() => lines() > 8);
  await find("@Sena boxes");
  expect(lines() > 0 && rows().some((words) => /boxes/.test(words))).toBe(true);
  await find("#one night left");
  expect(rows()).toEqual(["Labels", "One Night Left", "The Third Night, #choice"]);
  await app.keyboard.press("Enter");
  await app.waitUntil(() => place().startsWith("night3 · #choice"));
  // Names of every kind, a translated text and a variable among them.
  await find("rain");
  expect(rows()).toContain("Assets");
  await find("岩雄");
  await app.keyboard.press("Enter");
  await app.waitFor("label:Texts in 简体中文");
  await app.waitFor("label:In 简体中文");
  expect(app.value("label:In 简体中文")).toContain("岩雄");
  await leave("The Midnight Band");
});

test("commands are found as they are called, and done where they can be", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, folder } = studio;
  await app.waitFor("label:Scene");
  await app.wait(300);
  const before = await contents(folder);
  // Export is found among everything else, and among the commands.
  await find("export");
  await app.press("role:dialog >> Export the game");
  await app.waitFor("Export for Web");
  await app.keyboard.press("Escape");
  await app.keyboard.press("mod+shift+p");
  await app.waitFor(FIELD);
  expect(app.value(FIELD)).toBe(">");
  await picture(app, "finder-commands");
  await app.type(FIELD, "export");
  expect(rows()).toEqual(["Commands", "Export the game"]);
  await app.keyboard.press("Enter");
  await app.waitFor("Export for Web");
  await app.keyboard.press("Escape");

  // What the line at the caret offers in its menu is here too.
  await app.press("label:Sound: door >> nth=0");
  await app.keyboard.press("mod+shift+p");
  expect(rows()).toContain("Copy below");
  // What cannot be done from here says so and does nothing.
  await app.keyboard.press("Escape");
  await app.press("Story Map");
  await find(">drawer");
  expect(app.accessibility("role:option[/drawer/]")!.disabled).toBe(true);
  await app.keyboard.press("Enter");
  await app.wait(200);
  expect(app.shows(FIELD)).toBe(true);
  expect(rows()).not.toContain("Copy below");

  // Every key, with the place it belongs to.
  await app.keyboard.press("Escape");
  await app.keyboard.press("f1");
  await app.waitFor(FIELD);
  await app.wait(100);
  await picture(app, "finder-keys");
  await app.type(FIELD, "bold");
  expect(rows()[0]).toBe("In the script");
  await find("?problems wrong");
  expect(app.shows("No shortcut has these words.")).toBe(true);
  await find("?wrong with the game");
  await app.keyboard.press("Enter");
  await app.waitFor("role:tab[/^Problems/]");
  expect(await contents(folder)).toEqual(before);
  await leave("The Last Lamp on Lantern Hill");
});

test("another name, another language and another game are found as they are by then", async () => {
  const other = await copied(STARTER);
  try {
    studio = await openBand({ reducedMotion: true }, { recents: [{ folder: other.folder, title: "Lantern Hill" }] });
    const { app } = studio;
    await app.waitFor("label:Scene");
    await find("mast_night");
    if (await windowed(app, "the menu of what was found")) {
      // It is the one of the lists.
      await app.rightClick("role:option[mast night]");
      await app.press("Rename…");
      await app.clear("role:dialog >> label:Name");
      await app.type("role:dialog >> label:Name", "wet mast");
      await app.press("role:dialog >> Rename");
      await app.waitUntil(() => !app.shows("role:dialog >> Rename"));
      if (app.shows(FIELD)) await app.keyboard.press("Escape");
      await find("mast_night");
      expect(rows()).not.toContain("mast night");
      await find("wet mast");
      expect(rows()).toContain("wet mast");
    }
    await app.clear(FIELD);
    await app.type(FIELD, ">日本語");
    await app.keyboard.press("Enter");
    const words = TABLES["ja"];
    await app.waitFor(words["Write"]!);
    await app.keyboard.press("mod+k");
    const field = `role:dialog >> label:${words["Find anything"]}`;
    await app.waitFor(field);
    await app.type(field, "rain");
    const found = () => app.texts(`role:dialog >> label:${words["What was found"]} >> text:/\\S/`);
    await app.waitUntil(() => found().includes(words["Assets"]!));
    await app.keyboard.press("Escape");
    await leave("The Midnight Band", words["Close the game"]!);
    // Nothing of the one game is in the other.
    await app.press("label:Lantern Hill を開く");
    await app.waitFor(`label:${words["Find anything"]}`);
    await app.keyboard.press("mod+k");
    await app.waitFor(field);
    expect(app.value(field)).toBe("");
    await app.type(field, "studio rain");
    expect(found()).not.toContain("studio rain");
    await app.keyboard.press("Escape");
    await leave("The Last Lamp on Lantern Hill", words["Close the game"]!);
  } finally {
    studio.app.dispose();
    await clear(other.place);
  }
});
