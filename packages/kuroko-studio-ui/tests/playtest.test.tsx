// The game in a program of its own. It opens a window, and packages the player first where that is out of date, which
// takes minutes.
import { expect, test } from "nsh/test";

import { openStudio, ownWindow, pause, picture } from "./game";

test("a running game is told of changes, and starts anew for a changed screen", async () => {
  const studio = await openStudio();
  const { app } = studio;
  await app.waitFor("id:stage");
  await ownWindow(app, "line");

  const screen = await studio.read("ui/NameInput.tsx");
  await studio.write("ui/NameInput.tsx", `${screen}\n// Changed.\n`);
  await app.waitFor("The game's own screens changed");
  // Another change is no other notice, and it waits for whoever is in the game's window.
  await studio.write("ui/NameInput.tsx", `${screen}\n// Changed again.\n`);
  await app.wait(6000);
  expect(app.count("The game's own screens changed")).toBe(1);
  await picture(app, "playtest-outdated");
  // The program is made anew, which it cannot be while the old one runs.
  const made = () => studio.read(".kuroko/playtest/playtest.txt").catch(() => "");
  const before = await made();
  await app.press("Start it anew");
  // Only its screens are made anew: that can be done before anybody has read the notice.
  // The compiler takes its own time, whatever the app's clock says.
  for (let tries = 0; tries < 600 && ["", before].includes(await made()); tries++) await pause(app, 100);
  expect(["", before].includes(await made())).toBe(false);
  await app.waitUntil(() => !app.shows("Getting the game's own window ready"), { timeout: 60000 });

  await studio.write("ui/NameInput.tsx", screen);
  await app.waitFor("Start it anew");
  // Played here, it is not in its window too.
  await app.press("label:Play the game");
  await app.waitFor("New game");
  await app.waitUntil(() => !app.shows("Start it anew"), { timeout: 10000 });
  expect(app.texts().some((line) => line.includes("broke off"))).toBe(false);
  await app.wait(500);
  expect(app.shows("Start it anew")).toBe(false);
  await studio.end();
}, 1200000);
