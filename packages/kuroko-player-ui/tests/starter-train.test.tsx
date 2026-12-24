// Plays the starter game as a reader does, to its second ending. It also
// runs on a real platform (`nsh test tests/starter-train.test.tsx --target windows
// --headless`), where it saves a picture of each scene in `.nsh/shots/`.

import { expect, test } from "nsh/test";

import { begin } from "./reader";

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
