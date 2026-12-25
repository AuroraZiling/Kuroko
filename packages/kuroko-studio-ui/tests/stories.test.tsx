import { mkdir } from "fs/promises";
import { type App, afterEach, expect, test } from "nsh/test";

import { openBible, type Opened, openStudio, pause, picture, PICTURES, said, until } from "./game";

// What a story is told with beyond lines and jumps: parts that are called, chance, time to choose, the game's own
// directives, words that are set or explained.

const FILE = "scenes/ch01_post_office.scene.md";
let studio: Opened;
afterEach(() => studio.end());

const HEAD = `---
id: ch01_post_office
title: The Last Day of the Post Office
---

`;
const DIRECTIVES = `heartbeat:
  description: The picture beats once
  params: { how: 0.4, sound: }
  do: ["@camera shake={how}", "@se {sound}"]
`;

/** The Studio with a scene that begins with `body`. */
async function openAt(body: string, options: Parameters<typeof openStudio>[0] = {}): Promise<App> {
  studio = await openStudio({ reducedMotion: true, ...options });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await app.waitFor("id:stage");
  await mkdir(`${studio.folder}/glossary`, { recursive: true });
  await studio.write("glossary/mill.md", "# The old mill\n\nIt has stood still since the flood.\n");
  await studio.write("directives.yaml", DIRECTIVES);
  await studio.write(FILE, `${HEAD}${body}`);
  return app;
}

/** The whole script as it is on disk, everything saved. */
async function saved(): Promise<string> {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

/** Selects the last words of a line. */
async function selectEnd(app: App, line: string, words: number): Promise<void> {
  await app.press(`text:${line}`);
  await app.keyboard.press("End");
  for (let count = 0; count < words; count += 1) await app.keyboard.press("shift+ctrl+left");
  await app.waitFor("label:Bold");
}

test("words are set bold, slanted and in another font", async () => {
  const app = await openAt("## start\n\nThe lamp is on\n\nNobody is home\n");
  await studio.write("theme.json", '{ "preset": "glass-light", "typography": { "fonts": { "letter": "serif" } } }');
  await app.waitFor("text:Nobody is home");
  await selectEnd(app, "The lamp is on", 1);
  await app.press("label:Bold");
  expect(await saved()).toContain("The lamp is {b}on{/b}");
  await app.keyboard.press("mod+i");
  await app.press("label:Font");
  await app.press("letter");
  await picture(app, "words");
  expect(await saved()).toContain("The lamp is {font=letter}{b}{i}on{/i}{/b}{/font}");
  // With nothing selected these keys are the window's.
  await selectEnd(app, "Nobody is home", 1);
  await app.keyboard.press("mod+b");
  expect(await saved()).toContain("Nobody is {b}home{/b}");
  await app.keyboard.press("mod+b");
  expect(await saved()).toContain("Nobody is home");
});

test("words are explained by the glossary", async () => {
  const app = await openAt("## start\n\nMeet me by the mill\n");
  await app.waitFor("text:Meet me by the mill");
  await selectEnd(app, "Meet me by the mill", 1);
  await app.press("label:Explain");
  await app.press("The old mill");
  expect(await saved()).toContain("Meet me by the {term:mill|mill}");
  // The words stay, and what explains them can be another entry.
  await app.waitFor("label:Tag {term:mill|mill}");
  await app.press("label:Tag {term:mill|mill} >> nth=1");
  await app.waitFor("label:Explained by");
  await picture(app, "term");
  await app.clear("label:Words");
  await app.type("label:Words", "ruin");
  await app.submit("label:Words");
  expect(await saved()).toContain("Meet me by the {term:mill|ruin}");
});

test("the glossary is written among the notes", async () => {
  const app = await openAt("## start\n\nOne.\n");
  await openBible(app, "Notes");
  await app.waitFor("The old mill");
  await app.press("label:New glossary entry");
  await app.type("label:Title", "Night mail");
  await app.press("Create");
  await app.waitFor("label:Page");
  await app.type("label:Page", "\nLetters that leave after dark.");
  await picture(app, "glossary");
  await app.keyboard.press("mod+s");
  await app.wait(300);
  expect(await studio.read("glossary/night_mail.md")).toContain("# Night mail\n\nLetters that leave after dark.");
  // It is found, as every page is.
  await app.press("label:Find anything");
  await app.type("role:dialog >> label:Find anything", "after dark");
  await app.waitFor("Night mail · glossary/night_mail.md");
  await app.keyboard.press("Enter");
  // A closed game lets its folder go: the index of its words was open.
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Close the game");
  await app.waitFor("New game");
});

test("a directive of the game's own is a card with its values", async () => {
  const app = await openAt("## start\n\n@heartbeat sound=door\n\nOne.\n");
  await app.waitFor("label:Heartbeat: door");
  await app.press("label:Heartbeat: door");
  await app.waitFor("label:How");
  await picture(app, "own-directive");
  await app.type("label:How", "0.9");
  await app.submit("label:How");
  expect(await saved()).toContain("@heartbeat how=0.9 sound=door");
  // It is offered as the others are, and what changes on disk is known at once.
  await studio.write("directives.yaml", DIRECTIVES.replace("params: { how: 0.4, sound: }", "params: { how: 0.4, sound: paper }"));
  await pause(app, 300);
  await app.press("text:One.");
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/heart");
  await app.waitFor("label:What to write");
  await app.waitFor("The picture beats once");
  await app.keyboard.press("Enter");
  expect(await saved()).toContain("One.\n\n@heartbeat\n");
  await app.waitFor("label:Heartbeat");
});

test("a line that is no directive becomes one when the game says so", async () => {
  const app = await openAt("## start\n\n@flicker\n\nOne.\n");
  await app.waitFor("text:@flicker");
  await studio.write("directives.yaml", `${DIRECTIVES}flicker:\n  do: ["@fx noise"]\n`);
  await app.waitFor("label:/^Flicker/");
});

const PLACES = `## start

@call #weather(of="today") -> weather

@choice
- Ask again -> @call #weather
- Go in -> @jump #hall

## weather | The weather

@random roll = 1..6
@return "rain"

## hall

One.
`;

test("a part that is called comes back", async () => {
  const app = await openAt(PLACES);
  await app.waitFor("label:Plays “The weather”, and comes back with weather");
  await app.waitFor('label:Goes back with "rain"');
  await app.waitFor("label:/^Roll a number: roll: 1 to 6/");
  await picture(app, "called");
  await app.press("label:Plays “The weather”, and comes back with weather");
  await app.waitFor("label:Result goes to");
  // An option goes back too.
  await app.press("text:Go in >> nth=0");
  await app.waitFor("Option: Go in");
  await app.press("label:Leads to");
  await app.press("Back to where this part was called");
  expect(await saved()).toContain("- Go in -> @return\n");
  await app.waitFor("label:What the option does: goes back");
  // And the story map shows both ways of a call.
  await app.press("Story Map");
  // The whole story is in view first, and too small for the words on the lines.
  await app.press("label:Zoom in");
  await app.waitFor("label:/^and back, leads to The weather/");
  await picture(app, "called-map");
});

test("a choice has a time, and an option that is taken then", async () => {
  const app = await openAt("## start\n\nQuick!\n\n@choice\n- Left -> @jump #end\n- Right -> @jump #end\n\n## end\n\nOver.\n");
  await app.waitFor("text:Left");
  await app.press("text:Left >> nth=0");
  await app.waitFor("Option: Left");
  await app.press("The whole choice");
  await app.type("label:Time to choose, in seconds", "4");
  await app.submit("label:Time to choose, in seconds");
  await app.waitFor("taken after 4s");
  expect(await saved()).toContain("@choice timeout=4s default=1\n");
  await app.press("text:Right >> nth=0");
  await app.waitFor("Option: Right");
  await app.press("label:Take this option when the time is over");
  expect(await saved()).toContain("@choice timeout=4s default=2\n");
  await app.waitFor("label:/^What the option does: leads to end, taken after 4s/");
  await picture(app, "time");
  // Beside the script there is time to think: the menu waits.
  await app.wait(5000);
  expect(said(app)).toContain("Left");
  await app.clear("label:Time to choose, in seconds");
  await app.submit("label:Time to choose, in seconds");
  expect(await saved()).toContain("@choice\n- Left");
});

test("while the story plays the time runs", async () => {
  const app = await openAt("## start\n\n@choice timeout=1s default=2\n- Left -> @jump #left\n- Right -> @jump #right\n\n## left\n\nTo the left.\n\n## right\n\nTo the right.\n");
  await app.waitFor("text:Left");
  await app.press("text:Left >> nth=0");
  await app.waitUntil(() => said(app).includes("Left"));
  await app.press("label:Play from here");
  await app.waitUntil(() => said(app).includes("To the right."), { timeout: 5000 });
});

test("somebody has a face beside their words", async () => {
  const app = await openAt("## start\n\n**Rin** (smile): One.\n");
  await openBible(app, "Cast");
  await app.press("Rin");
  await app.dropFiles("label:smile, still to be drawn", [`file:///${PICTURES}/body.png`]);
  await app.waitFor("label:smile");
  await app.press("Cut out");
  await app.waitFor("label:Size, of the face");
  // One picture is enough to place it by.
  expect(app.texts()).not.toContain("Their picture is still to be made");
  await app.press("label:Every line has a voice");
  await picture(app, "face");
  const card = () => studio.read("characters/rin.yaml");
  await until(app, async () => (await card()).includes("voiced: true"));
  expect(await card()).toMatch(/face:.*size: 0\.22|face:\n\s+x: 0\.5/s);
  await app.press("Own pictures");
  await until(app, async () => (await card()).includes("assets/chars/rin/face_{expression}.png"));
  await app.press("role:tab >> text:None");
  await until(app, async () => !(await card()).includes("face"));
});

test("the look has fonts for words, and a place for the face", async () => {
  const app = await openAt("## start\n\nOne.\n");
  await app.press("Look");
  await app.press("Add a font");
  await app.waitFor("label:Name of letter");
  const theme = async () => JSON.parse(await studio.read("theme.json"));
  expect((await theme()).typography.fonts).toEqual({ letter: "serif" });
  await app.clear("label:Name of letter");
  await app.type("label:Name of letter", "Old hand");
  await app.submit("label:Name of letter");
  await app.waitFor("label:Name of old_hand");
  await picture(app, "look-fonts");
  expect((await theme()).typography.fonts).toEqual({ old_hand: "serif" });
  await app.press("label:Side of the face >> text:Right");
  expect((await theme()).dialogue.face).toEqual({ side: "right" });
  await app.press("label:Side of the face: as the preset has it");
  expect((await theme()).dialogue?.face?.side).toBe(undefined);
});
