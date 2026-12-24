import { type App, expect, test } from "nsh/test";

import { begin, LINES, next, play } from "./play";

const CGS = `
@cg tea "Tea in the garden"
One.

@cg kiss_1 "A kiss"
Two.

@cg kiss_3 "Later"
Three.

@ending good "The End"
`;
const MANIFEST = { gallery: { groups: [{ title: "Rin's kiss", cgs: ["kiss_1", "kiss_2", "kiss_3"] }] } };
/** Behind the end nobody reaches, so the project knows of it. */
const UNSEEN = `${CGS}\n## never\n@cg kiss_2 "Unseen"\nFour.\n\n@ending bad\n`;

/** What the interface and the music played, in order. */
const heard = (app: App) => (app.texts("id:heard")[0] ?? "").split(", ").filter(Boolean);

test("pictures of a group share a place, and what was not seen is counted", async () => {
  const app = await play(UNSEEN, { params: { manifest: MANIFEST } });
  expect(app.shows("Gallery")).toBe(true);
  await app.press("Gallery");
  await app.waitFor("0 of 4");
  expect(app.shows("label:/kiss/")).toBe(false);
  await app.press("label:Close");
  await app.press("New game");
  for (let i = 0; i < 3; i++) await next(app);
  await app.waitFor("The End");
  await app.press("Title screen");
  await app.press("Gallery");
  await app.waitFor("3 of 4");
  await app.waitFor("label:Rin's kiss, 2 of 3");

  await app.press("label:Rin's kiss, 2 of 3");
  await app.waitFor("Rin's kiss · 1 of 3");
  // The second was not seen: the third comes next, then the next group.
  await app.press("label:Next picture");
  await app.waitFor("Rin's kiss · 3 of 3");
  await app.keyboard.press("right");
  await app.waitUntil(() => !app.shows("text:/^Rin's kiss ·/"));
  await app.keyboard.press("left");
  await app.waitFor("Rin's kiss · 3 of 3");
  await app.press("label:Previous picture");
  await app.waitFor("Rin's kiss · 1 of 3");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("text:/^Rin's kiss ·/"));
  expect(app.shows("3 of 4")).toBe(true);
});

const SONGS = `
@bgm calm
One.

@bgm storm
Two.

Three.
`;

test("the music room plays what was heard, and gives back the story's music", async () => {
  const manifest = { music: { calm: { title: "Calm sea", composer: "Ren", order: 1 }, storm: { title: "Storm" } } };
  const assets = ["assets/audio/bgm/calm.ogg", "assets/audio/bgm/storm.ogg"];
  const app = await begin(SONGS, { params: { manifest, assets, listening: true } });
  await app.waitFor("label:One.");
  expect(heard(app).at(-1)).toBe("music calm");
  await app.keyboard.press("escape");
  await app.press("Title screen");
  await app.press("Return");
  await app.waitFor("New game");
  await app.press("Gallery");
  await app.waitFor("1 of 2");
  expect(app.shows("Storm")).toBe(false);
  await app.press("label:Calm sea, Ren");
  await app.waitUntil(() => app.accessibility("label:Calm sea, Ren")!.pressed === "true");
  await app.press("label:Close");
  await app.waitUntil(() => !app.shows("label:Calm sea, Ren"));
  // The title screen had none, and has none again.
  const played = ["music calm", "no music"];
  expect(heard(app).slice(-4)).toEqual([...played, ...played]);

  // Pressed again it ends, and so it does where the player goes on.
  await app.press("Gallery");
  await app.press("label:Calm sea, Ren");
  await app.press("label:Calm sea, Ren");
  expect(heard(app).slice(-2)).toEqual(played);
  await app.press("label:Close");
  await app.press("New game");
  await app.waitFor("label:One.");
  await next(app);
  await app.waitFor("label:Two.");
  expect(heard(app).at(-1)).toBe("music storm");
});

const SOUNDS = { sounds: { move: "ui/move", press: "ui/press", open: "ui/open", close: "ui/close" } };
const FILES = ["move", "press", "open", "close"].map((name) => `assets/audio/se/ui/${name}.ogg`);

test("the interface makes the sounds of the theme, and none without", async () => {
  for (const theme of [SOUNDS, {}]) {
    const app = await begin(LINES, { params: { theme, assets: FILES, listening: true } });
    await app.waitFor("label:The first line.");
    await app.clock!.runFor(500);
    const from = heard(app).length;
    const since = () => heard(app).slice(from);
    await app.hover("label:Backlog");
    await app.clock!.runFor(500);
    await app.press("label:Backlog");
    await app.clock!.runFor(500);
    await app.press("label:Back to the story");
    await app.clock!.runFor(500);
    expect(since()).toEqual("sounds" in theme ? ["move", "open", "close"] : []);
  }
});

test("the volume of the interface is there only for who hears it", async () => {
  for (const theme of [SOUNDS, {}]) {
    const app = await play(LINES, { params: { theme, assets: FILES } });
    await app.press("Settings");
    await app.waitFor("Text speed");
    expect(app.shows("Interface")).toBe("sounds" in theme);
  }
});
