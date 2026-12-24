// Plays the starter game as a reader does, to its first ending. It also
// runs on a real platform (`nsh test tests/starter.test.tsx --target windows
// --headless`), where it saves a picture of each scene in `.nsh/shots/`.

import { open, test } from "nsh/test";

import { begin, SETTINGS } from "./reader";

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
