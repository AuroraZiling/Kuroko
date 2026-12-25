// A game from nothing to what is given away, as a writer makes it. The first run takes
// minutes: it packages the player, and the game it plays has a window of its own.

import { mkdir, readdir, readFile, writeFile } from "fs/promises";
import { expect, open, test } from "nsh/test";

import { clear, GAMES, openBible, ownWindow, picture, STARTER } from "./game";

test("a game from nothing to its exports", async () => {
  const place = `${GAMES}/e2e-${Date.now()}`;
  await mkdir(place, { recursive: true });
  const folder = `${place}/night-train`;
  const read = async (file: string) => (await readFile(`${folder}/${file}`, "utf8")).replaceAll("\r\n", "\n");
  const shot = (name: string) => picture(app, `e2e-${name}`);
  const app = await open("../App.tsx", {
    platform: "windows",
    width: 1480,
    height: 920,
    // New games go beside the one before.
    storage: { studio: JSON.stringify({ recents: [{ folder: `${place}/before`, title: "Before" }], scheme: "light" }) },
  });

  await app.press("New game");
  await app.type("role:dialog >> label:Title", "Night Train");
  await shot("1-new");
  await app.press("Create");
  await app.waitFor("label:Find anything", { timeout: 20000 });
  await app.waitFor("id:stage");
  console.log("made", folder);

  // Somebody new, with a face.
  await openBible(app, "Cast");
  await app.press("label:New character");
  await app.type("role:dialog >> label:Name", "Mio");
  await app.press("Create");
  await app.waitFor("label:Add an expression");
  await app.press("label:Add an expression");
  await app.type("role:dialog >> label:Name", "smile");
  await app.press("Add");
  await app.waitFor("label:smile, still to be drawn");
  await app.dropFiles("label:smile, still to be drawn", [`file:///${STARTER}/assets/bg/hill.png`]);
  await app.waitFor("id:figure >> label:Mio, smile");
  await shot("2-cast");

  // Written as it looks, then as it is written.
  await app.press("Write");
  await app.press("label:/^Scene: .* Open another/");
  await app.press("New scene…");
  await app.type("role:dialog >> label:Title", "Platform nine");
  await app.press("Create");
  const scene = "scenes/platform_nine.scene.md";
  // The first scene of a new game begins with the same words.
  await app.waitFor("text:platform_nine");
  await app.press("text:Something happens here.");
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/show");
  await app.waitFor("label:What to write");
  await app.keyboard.press("Enter");
  await app.wait(300);
  await app.keyboard.press("Escape");
  await app.wait(300);
  await app.keyboard.press("mod+s");
  await app.wait(300);
  console.log(await read(scene));
  await app.press("Source");
  await app.waitFor("label:Script");
  await writeFile(
    `${folder}/${scene}`,
    `${(await read(scene)).trimEnd()}\n\n@show mio/smile\n\n**Mio** (smile): The last one is always late.\n\nThe rails hum.\n`,
  );
  await app.waitUntil(() => (app.value("label:Script") ?? "").includes("The rails hum."));
  await app.press("Visual");
  await app.waitUntil(() => app.texts().some((line) => line.includes("The rails hum.")));
  await shot("3-visual");

  // On the stage, moved by hand.
  await app.press("text:The last one is always late.");
  await app.waitFor("id:stage >> label:Mio, smile");
  await app.wait(1200);
  await app.drag("id:stage >> label:Mio, smile", { x: 70, y: 0 });
  await app.wait(400);
  await app.keyboard.press("mod+s");
  await app.wait(400);
  await shot("4-dragged");
  expect(/@show mio\/smile at=\(0\.\d+, 1\)/.test(await read(scene))).toBe(true);

  // Edited elsewhere: in the script and on the stage at once.
  await writeFile(`${folder}/${scene}`, (await read(scene)).replace("always late", "never late"));
  await app.waitUntil(() => app.texts().some((line) => line.includes("The last one is never late.")));
  await app.wait(500);
  await shot("5-reloaded");

  // The whole game: here, then in a program of its own.
  await app.press("label:Play the game");
  await app.press("New game");
  await app.waitFor("label:Q.Save");
  await shot("6-here");
  await app.press("Back to Studio");
  await app.waitFor("label:Play the game");
  await ownWindow(app, "title");
  console.log("playing");
  await app.wait(12000);
  await shot("7-playing");
  await app.press("label:Ways to play");
  await app.press("Close the game's window");
  await app.wait(3000);
  expect(app.texts().some((line) => line.includes("broke off"))).toBe(false);
  console.log("stopped");

  // And out.
  await app.press("Look");
  await app.press("label:Paper");
  await app.press("Export");
  await app.press("Export for Web");
  await app.waitUntil(() => app.texts().some((line) => /^(Exported:|\d+ problems? to solve)/.test(line)), { timeout: 600000 });
  await shot("8-exported");
  console.log(app.texts().find((line) => line.startsWith("Exported:")) ?? "not exported");
  expect((await read("dist/web/index.html")).includes("Night Train")).toBe(true);
  await app.press("Export for Windows");
  await app.waitUntil(() => app.texts().filter((line) => line.startsWith("Exported:")).length === 2, { timeout: 600000 });
  expect((await readdir(`${folder}/dist/windows`)).includes("Night Train.exe")).toBe(true);
  app.dispose();
  await clear(place);
}, 1200000);
