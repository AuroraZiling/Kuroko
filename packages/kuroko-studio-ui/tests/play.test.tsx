// The whole game in Studio's own window.
import { type App, afterEach, expect, test } from "nsh/test";

import { openBible, type Opened, openStudio, pause, picture, said } from "./game";

let studio: Opened;
afterEach(() => studio.end());

/** Music in the room helps nobody, nor does waiting for the typewriter. */
const PROFILE = { "app.kuroko.starter:profile": JSON.stringify({ preferences: { master_volume: 0, text_speed: 0 } }) };

/** Every press takes seconds in a real window. */
const LONG = 120000;

const plays = (app: App) => app.shows("id:player");

/** Reads on until `selector` shows. */
async function until(app: App, selector: string): Promise<void> {
  for (let presses = 0; !app.shows(selector); presses++) {
    if (presses === 100) throw new Error(`${selector} never showed; there is: ${app.texts().join(" | ")}`);
    await app.keyboard.press("space");
    await app.wait(30);
  }
}

test("the game opens at its title, and is left at the line the script then shows", async () => {
  studio = await openStudio({ storage: PROFILE });
  const { app } = studio;
  await openBible(app, "Cast");
  await app.press("label:Play the game");
  await app.waitFor("New game");
  await app.wait(300);
  await picture(app, "play-title");

  // A screen of the game's own is stood in for.
  await app.press("New game");
  await until(app, "text:ui:NameInput");
  await app.wait(400);
  await picture(app, "play-stand-in");
  await app.press("Continue");
  await until(app, "label:/^Forty years/");
  await app.wait(300);
  await picture(app, "play-story");

  // Its menu leaves Studio's bar where it is.
  await app.keyboard.press("escape");
  await app.press("Settings");
  await app.wait(400);
  await picture(app, "play-menu");
  await app.press("role:dialog >> Back to Studio");
  await app.waitUntil(() => !plays(app));

  // The writer is where they were, and the script is where the story was.
  await app.waitFor("label:New character");
  await app.press("Write");
  await app.waitUntil(() => said(app).includes("Forty years"));
  await app.wait(300);
  await picture(app, "play-back");
}, LONG);

test("it plays from the line at the caret, and takes in what changes", async () => {
  studio = await openStudio({ storage: PROFILE });
  const { app, read, write } = studio;
  await app.waitFor("id:stage");
  await app.press("text:/Forty years/");
  await app.wait(300);
  await app.keyboard.press("shift+f5");
  await app.waitFor("id:player >> label:/^Forty years/");
  expect(app.shows("New game")).toBe(false);

  const file = "scenes/ch01_post_office.scene.md";
  await write(file, (await read(file)).replace("Forty years", "Fifty years"));
  await app.waitFor("id:player >> label:/^Fifty years/");
  // While it is no game, the one that is played stays.
  const manifest = await read("kuroko.json");
  await write("kuroko.json", "{");
  await pause(app, 1000);
  expect(app.shows("id:player >> label:/^Fifty years/")).toBe(true);
  await write("kuroko.json", manifest);
  await pause(app, 500);

  await app.keyboard.press("shift+f5");
  await app.waitUntil(() => !plays(app));
  // Studio's keys are its own again.
  await app.keyboard.press("mod+k");
  await app.waitFor("role:dialog >> label:Find anything");
}, LONG);

test("what was saved is there the next time", async () => {
  studio = await openStudio({ storage: PROFILE });
  const { app } = studio;
  await app.press("label:Play the game");
  await app.press("New game");
  await app.waitFor("label:Q.Save");
  await app.press("label:Q.Save");
  await app.waitFor("Saved");
  await app.press("Back to Studio");
  await app.waitUntil(() => !plays(app));
  await app.press("label:Play the game");
  await app.waitFor("Continue");
}, LONG);

test("files that are no game are not played", async () => {
  studio = await openStudio();
  const { app, write } = studio;
  await write("kuroko.json", "{");
  await pause(app, 1000);
  await app.press("label:Play the game");
  await app.waitFor("The game cannot be played yet");
  await picture(app, "play-broken");
  expect(plays(app)).toBe(false);
}, LONG);
