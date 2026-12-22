// Plays the starter game as a reader does, to both of its endings. It also
// runs on a real platform (`nsh test tests/starter.test.tsx --target windows
// --headless`), where it saves a picture of each scene in `.nsh/shots/`.

import { type App, expect, open, test } from "nsh/test";

/** A test must not play music in the room, nor wait for the typewriter. */
const SETTINGS = { "app.kuroko.starter:profile": JSON.stringify({ preferences: { master_volume: 0, text_speed: 0 } }) };

class Reader {
  constructor(
    readonly app: App,
    /** Whether the platform draws anything: a headless run does not. */
    readonly draws: boolean,
  ) {}

  async shot(name: string): Promise<void> {
    if (this.draws) await this.app.screenshot(`.nsh/shots/${name}.png`);
  }

  /** Reads on until `selector` shows. */
  async until(selector: string): Promise<void> {
    for (let clicks = 0; clicks < 200; clicks++) {
      if (this.app.shows(selector)) return;
      await this.app.keyboard.press("space");
      await this.app.wait(30);
    }
    throw new Error(`${selector} never showed; there is: ${this.app.texts().join(" | ")}`);
  }

  /** Lets animations and the text run out, for a picture. */
  async settle(ms = 1600): Promise<void> {
    if (this.draws) await this.app.wait(ms);
  }
}

async function begin(): Promise<Reader> {
  const app = await open("../App.tsx", { platform: "windows", width: 1280, height: 720, storage: SETTINGS });
  await app.waitFor("New game");
  const draws = await app.screenshot().then(
    () => true,
    () => false,
  );
  return new Reader(app, draws);
}

test("it plays inside another app as well", async () => {
  const app = await open("../App.tsx", { platform: "windows", width: 1280, height: 720, storage: SETTINGS, host: { handlers: { greet: "Hello" } } });
  await app.press("New game");
  await app.waitFor("label:/closes today/");
  for (let clicks = 0; clicks < 10 && !app.shows("label:/^You came/"); clicks++) {
    await app.keyboard.press("space");
    await app.wait(100);
  }
  await app.waitFor("label:/^You came/");
});

test("the letter is read, and the lamp stays lit", async () => {
  const reader = await begin();
  const { app } = reader;
  await reader.settle();
  await reader.shot("01-title");
  await app.press("New game");
  await reader.settle(700);
  await reader.shot("02-transition");
  await reader.until("text:ui:NameInput");
  await reader.settle(500);
  await reader.shot("03-call");
  await app.press("Continue");
  await reader.until("label:\"Yuma.\" Good. Now you're part of its history.");
  await reader.settle();
  await reader.shot("04-line");
  await reader.until("label:Forty years, and the last page gets the best handwriting. That seems fair.");
  await reader.settle();
  await reader.shot("05-two-characters");
  await reader.until("label:Yes, postmaster.");
  await reader.settle();
  await reader.shot("06-ruby");
  await reader.until("Read it together");
  await reader.settle(700);
  await reader.shot("07-choice");
  await app.press("label:Read it together");
  await reader.until("label:/^I built this place because the hill had no lamp/");
  await reader.settle(5000);
  await reader.shot("08-nvl");
  await reader.until("label:Outside, the wind has the hill to itself.");
  await reader.settle();
  await reader.shot("09-hill");
  await reader.until("Stay until the lamp goes out");
  await app.press("label:Stay until the lamp goes out");
  await reader.until("label:The lamp burns for another two hours and eleven minutes. Neither of you looks at the time.");
  await reader.settle();
  await reader.shot("10-cg");
  await reader.until("The Lamp Stays Lit");
  await reader.settle();
  await reader.shot("11-ending");
  await app.press("Title screen");
  await app.press("Gallery");
  await app.waitFor("1 of 2");
  await reader.settle(600);
  await reader.shot("12-gallery");
}, 240_000);

test("the letter stays sealed, and the last train leaves", async () => {
  const reader = await begin();
  const { app } = reader;
  await app.press("New game");
  await reader.until("text:ui:NameInput");
  await app.press("Continue");
  await reader.until("Leave it sealed, and put it in the last mailbag");
  await app.press("label:Leave it sealed, and put it in the last mailbag");
  await reader.until("Stay until the lamp goes out");
  await reader.settle(700);
  await reader.shot("20-locked");
  expect(app.shows("She isn't sure you mean it")).toBe(true);

  // Save, look at the menu's pages, and come back to the same place.
  await app.press("label:Save");
  await app.press("id:slot-1");
  await app.waitFor("Saved");
  await reader.settle(700);
  await reader.shot("21-save");
  await app.press("role:tab[Backlog]");
  await reader.settle(600);
  await reader.shot("22-backlog");
  await app.press("role:tab[Settings]");
  await reader.settle(600);
  await reader.shot("23-settings");
  await app.press("label:Back to the story");
  await reader.settle(500);

  await app.press("label:Walk her to the last train");
  await reader.until("label:You didn't have to walk me all the way.");
  await reader.settle();
  await reader.shot("24-rain");
  await app.press("label:Load");
  await app.press("id:slot-1");
  await reader.settle(500);
  await reader.shot("25-confirm");
  await app.press("label:Load this save? >> Load");
  await app.waitFor("Stay until the lamp goes out");
  await app.press("label:Walk her to the last train");
  await reader.until("The Last Train Down");
  await reader.settle();
  await reader.shot("26-ending");
}, 240_000);
