import { afterEach, expect, test } from "nsh/test";

import { type Opened, openStudio } from "./game";

let studio: Opened;
afterEach(() => studio.end());

test("the keys lead through the workspaces", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.keyboard.press("mod+1");
  await app.waitFor("label:New character");
  await app.keyboard.press("mod+2");
  await app.waitFor("2 endings");
  await app.keyboard.press("mod+4");
  await app.waitFor("label:Noir");
  await app.keyboard.press("mod+3");
  await app.waitFor("label:Scene");
});

test("a part on the storyboard opens in the script", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("Storyboard");
  await app.press("label:Until It Goes Out, ending lamp");
  await app.waitFor("label:Scene");
  await app.waitUntil(() => app.texts().includes("Until It Goes Out"));
});

test("anything is found by its words", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.keyboard.press("mod+k");
  await app.type("role:dialog >> label:Find anything", "best handwriting");
  await app.waitUntil(() => app.texts().some((line) => line.includes("Forty years")));
  await app.wait(300);
  await app.screenshot(".nsh/shots/finder.png");
  await app.keyboard.press("Enter");
  // The caret is in the line: its details show.
  await app.waitFor("label:Shown as");
  // A closed game lets its folder go: the index of its words was open.
  await app.press("The Last Lamp on Lantern Hill");
  await app.wait(300);
  await app.press("Close the game");
  await app.waitFor("New game");
});

test("the menu of the game sets the look and closes the game", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.press("The Last Lamp on Lantern Hill");
  await app.press("Dark");
  await app.wait(200);
  await app.screenshot(".nsh/shots/script-dark.png");
  await app.press("Bible and cast");
  await app.wait(300);
  await app.screenshot(".nsh/shots/world-dark.png");
  await app.press("Storyboard");
  await app.wait(200);
  await app.screenshot(".nsh/shots/board-dark.png");
  await app.press("Theme and export");
  await app.wait(400);
  await app.screenshot(".nsh/shots/look-dark.png");
  await app.press("label:Ways to play");
  await app.wait(200);
  await app.screenshot(".nsh/shots/play-menu-dark.png");
  await app.keyboard.press("Escape");
  await app.press("The Last Lamp on Lantern Hill");
  await app.wait(300);
  await app.press("Close the game");
  await app.waitFor("New game");
  await app.screenshot(".nsh/shots/welcome-dark.png");
  expect(JSON.parse(app.storage()["studio"]!).scheme).toBe("dark");
});
