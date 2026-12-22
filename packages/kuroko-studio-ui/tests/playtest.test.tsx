// The game in a program of its own. It opens a window, and packages the player first where that is out of date, which
// takes minutes.
import { expect, test } from "nsh/test";

import { openStudio } from "./game";

const READY = { timeout: 600000 };

test("a running game is told of changes, and starts anew for a changed screen", async () => {
  const studio = await openStudio();
  const { app } = studio;
  await app.press("Stage and script");
  await app.waitFor("id:stage");
  // F5 alone reloads the app in hosts under development.
  await app.keyboard.press("shift+f5");
  await app.waitFor("label:Stop the game", READY);

  const screen = await studio.read("ui/NameInput.tsx");
  await studio.write("ui/NameInput.tsx", `${screen}\n// Changed.\n`);
  await app.waitFor("The game's own screens changed");
  // Another change is no other notice, and it waits for whoever is in the game's window.
  await studio.write("ui/NameInput.tsx", `${screen}\n// Changed again.\n`);
  await app.wait(6000);
  expect(app.count("The game's own screens changed")).toBe(1);
  await app.screenshot(".nsh/shots/playtest-outdated.png");
  // The program is made anew, which it cannot be while the old one runs.
  const made = () => studio.read(".kuroko/playtest/playtest.txt").catch(() => "");
  const before = await made();
  await app.press("Start it anew");
  for (let tries = 0; tries < 100 && ["", before].includes(await made()); tries++) await app.wait(100);
  expect(["", before].includes(await made())).toBe(false);
  await app.waitFor("label:Stop the game", READY);

  await studio.write("ui/NameInput.tsx", screen);
  await app.waitFor("Start it anew");
  await app.press("label:Stop the game");
  await app.waitFor("label:Play the game");
  expect(app.texts().some((line) => line.includes("broke off"))).toBe(false);
  await app.wait(500);
  expect(app.shows("Start it anew")).toBe(false);
  await studio.end();
}, 1200000);
