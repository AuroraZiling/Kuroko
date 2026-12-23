import { type App, expect, open, test } from "nsh/test";

/** Opens the player at `scene`, on a clock the test moves. */
async function play(scene: string, more: { storage?: Record<string, string>; params?: object; width?: number; height?: number } = {}): Promise<App> {
  const { params, ...options } = more;
  const app = await open("./game.tsx", {
    clock: {},
    platform: "windows",
    width: 1280,
    height: 720,
    ...options,
    host: { params: { scene, ...params } },
  });
  await app.waitFor("New game");
  return app;
}

/** Starts a new game and reads up to its first beat. */
async function begin(scene: string, more = {}): Promise<App> {
  const app = await play(scene, more);
  await app.press("New game");
  return app;
}

/** Reads the line to its end, then goes on to the next beat. */
async function next(app: App): Promise<void> {
  await app.clock!.runFor(3000);
  await click(app);
}

/** A click on the stage. */
async function click(app: App): Promise<void> {
  await app.press("id:player", { position: { x: 640, y: 200 } });
  await app.clock!.runFor(50);
}

const LINES = `
**Rin**: The first line.

**Rin**: The second line.

The third line, which nobody says.

The fourth line.
`;

test("a line is written, shown at a click, and left at the next", async () => {
  const app = await begin(`
**Rin**: The first line, and it is long enough that nobody could have read it to the end yet.
${LINES}`);
  await app.waitFor("label:/^The first line, and/");
  await click(app);
  expect(app.shows("label:The first line.")).toBe(false);
  await click(app);
  await app.waitFor("label:The first line.");
  await next(app);
  await app.waitFor("label:The second line.");
  await app.waitFor("Rin");
  await next(app);
  await app.waitFor("label:The third line, which nobody says.");
  await app.waitUntil(() => !app.shows("Rin"));
});

test("writing a line never lays it out again", async () => {
  const words = "Counterrevolutionaries misunderstood incomprehensibilities notwithstanding ".repeat(3).trim();
  const app = await begin(`**Rin**: ${words} {wave}waving{/wave} {ruby:post|mail} {color=#ff0000}red{/color} end.`);
  await app.clock!.runFor(600);
  const before = app.workCounts();
  const line = app.layout("label:/^Counter/");
  await app.clock!.runFor(1500);
  const after = app.workCounts();
  expect(after.commits).toBeGreaterThan(before.commits);
  expect(after.textMeasures).toBe(before.textMeasures);
  expect(app.layout("label:/^Counter/")).toEqual(line);
});

test("a pause waits for the player, and staging runs inside a line", async () => {
  const app = await begin("@show rin/normal\n\n**Rin**: One, and then a few more words before anything happens. {do: @show rin/shy} Two. {w} Three.\n\nAfter.");
  await app.waitFor("A work apron");
  await app.waitFor("Turned away");
  await app.clock!.runFor(3000);
  await next(app);
  await app.clock!.runFor(1000);
  expect(app.shows("label:After.")).toBe(false);
  await next(app);
  await app.waitFor("label:After.");
});

test("a line can end by itself", async () => {
  const app = await begin("Wait for it... {nw}\n\nThere.");
  await app.waitFor("label:There.");
});

const MENU = `
**Rin**: Which one?

@choice
- The red one -> @set love += 2; @jump #red
- The locked one [disabled_if: love < 5, hint: "Not yet"] -> @jump #red
- The blue one -> @jump #blue

## red
You took the red one.

@ending good "Red Ending"

## blue
You took the blue one.
`;

test("a menu takes one answer, and shows why another is locked", async () => {
  const app = await begin(MENU);
  await next(app);
  await app.waitFor("The red one");
  await app.waitFor("Not yet");
  expect(app.shows("Which one?") || app.shows("label:Which one?")).toBe(true);
  await expect(app.press("label:/^The locked one/")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  await app.press("label:The red one");
  await app.waitFor("label:You took the red one.");
  await app.waitFor("label:Love: 2");
});

test("numbers and arrows choose", async () => {
  const app = await begin(MENU);
  await next(app);
  await app.waitFor("The red one");
  await app.keyboard.press("3");
  await app.waitFor("label:You took the blue one.");
  await app.keyboard.press("pageup");
  await app.waitFor("The red one");
  await app.keyboard.press("down");
  await app.keyboard.press("down");
  await app.keyboard.press("up");
  await app.keyboard.press("enter");
  await app.waitFor("label:You took the red one.");
});

test("an ending shows its card and leads back to the title", async () => {
  const app = await begin(MENU);
  await next(app);
  await app.press("label:The red one");
  await app.waitFor("label:You took the red one.");
  await next(app);
  await app.waitFor("Red Ending");
  await click(app);
  expect(app.shows("Red Ending")).toBe(true);
  await app.press("Title screen");
  await app.waitFor("New game");
  await app.press("Gallery");
  await app.waitFor("Red Ending");
  await app.waitFor("1 of 1");
});

test("the wheel and the backlog go back", async () => {
  const app = await begin(LINES);
  for (let i = 0; i < 2; i++) await next(app);
  await app.waitFor("label:The third line, which nobody says.");
  await app.wheel("id:player", { y: -120 });
  await app.waitFor("label:The second line.");
  await app.keyboard.press("b");
  await app.waitFor("label:Go back to: The first line.");
  await app.press("label:Go back to: The first line.");
  await app.waitFor("label:The first line.");
  await app.waitUntil(() => !app.shows("label:Close") && !app.shows("label:Back to the story"));
});

test("a save is loaded again, in this run and the next", async () => {
  const app = await begin(LINES);
  await next(app);
  await app.waitFor("label:The second line.");
  await app.press("label:Save");
  await app.press("id:slot-2");
  await app.waitFor("Saved");
  await app.press("label:Back to the story");
  await next(app);
  await app.waitFor("label:The third line, which nobody says.");
  await app.press("label:Load");
  await app.press("id:slot-2");
  await app.waitFor("Load this save?");
  await app.press("Cancel");
  await app.press("id:slot-2");
  await app.press("label:Load this save? >> Load");
  await app.waitFor("label:The second line.");

  const again = await play(LINES, { storage: app.storage() });
  await again.press("Continue");
  await again.waitFor("label:The second line.");
});

test("a slot with a save asks before it is overwritten or deleted", async () => {
  const app = await begin(LINES);
  await app.press("label:Save");
  await app.press("id:slot-1");
  await app.waitFor("Saved");
  await app.press("id:slot-1");
  await app.waitFor("Overwrite Slot 1?");
  await app.press("Overwrite");
  await app.press("label:Delete Slot 1");
  await app.waitFor("Delete Slot 1?");
  await app.press("Delete");
  await app.waitFor("label:Slot 1, empty");
});

test("a full device says so, and keeps the progress once a save is gone", async () => {
  const full = { "com.example.test:save:3": "x".repeat(5 * 1024 * 1024 - 40) };
  const app = await play(LINES, { storage: full });
  await app.waitFor("Your progress and settings are not being kept: there is no room left. Delete a save.");
  await app.press("New game");
  await app.waitFor("label:The first line.");
  await app.press("label:Save");
  await app.press("id:slot-1");
  await app.waitFor("Not saved: there is no room left. Delete a save, then try again.");
  expect(app.shows("label:Slot 1, empty")).toBe(true);
  expect(Object.keys(app.storage())).toEqual(["com.example.test:save:3"]);
});

test("quick save and quick load", async () => {
  const app = await begin(LINES);
  await app.waitFor("label:The first line.");
  await expect(app.press("label:Q.Load")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  await app.keyboard.press("f5");
  await app.waitFor("Saved");
  await next(app);
  await app.waitFor("label:The second line.");
  await app.press("label:Q.Load");
  await app.press("label:Load this save? >> Load");
  await app.waitFor("label:The first line.");
});

test("a custom screen answers the story, and a wrong answer leaves it open", async () => {
  const app = await begin("@call ui:Sign() -> name\n\nHello, {{name}}.");
  await app.waitFor("Sign here");
  await app.press("label:Sign with a number");
  await app.clock!.runFor(300);
  expect(app.shows("Sign here")).toBe(true);
  await app.press("label:Sign as Mio");
  await app.waitFor("label:Hello, Mio.");
});

test("a screen that is not made yet has a storyboard and its mock value", async () => {
  const app = await begin("@call ui:Later() -> name\n\nHello, {{name}}.");
  await app.waitFor("text:ui:Later");
  await app.press("Continue");
  await app.waitFor("label:Hello, Mock.");
});

test("what a host does not run is stood in for", async () => {
  const app = await begin("@call logic:double(n=21) -> love\n\nLove is {{love}}.\n\n@call ui:Sign() -> name\n\nHello, {{name}}.", { params: { hosted: true } });
  await app.waitFor("label:Love is 0.");
  await next(app);
  await app.waitFor("text:ui:Sign");
  await app.waitFor("text:/^The game.s own screens run in/");
  await app.press("Continue");
  await app.waitFor("label:Hello, Mock.");
});

test("the host's bar stays over the menu", async () => {
  const app = await begin(LINES, { params: { hosted: true } });
  await app.waitFor("label:The first line.");
  expect(app.layout("id:player")).toMatchObject({ x: 0, y: 40, width: 1280, height: 680 });
  await app.keyboard.press("escape");
  await app.clock!.runFor(500);
  const page = app.layout("role:dialog >> label:Back to the story")!;
  expect(page.y).toBeGreaterThan(40);
  await app.press("role:dialog >> Leave the game");
  await app.waitFor("role:dialog >> Gone");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("role:dialog"));
});

test("a function runs without the player", async () => {
  const app = await begin("@call logic:double(n=21) -> love\n\nDone.");
  await app.waitFor("label:Done.");
  await app.waitFor("label:Love: 42");
});

test("the interface hides and comes back", async () => {
  const app = await begin(LINES);
  await app.waitFor("label:The first line.");
  await app.press("label:Hide");
  await app.waitUntil(() => !app.shows("label:The first line."));
  await app.press("id:player");
  await app.waitFor("label:The first line.");
  await app.keyboard.press("h");
  await app.waitUntil(() => !app.shows("label:The first line."));
  await app.keyboard.press("escape");
  await app.waitFor("label:The first line.");
});

test("auto mode reads on by itself, and skipping stops at what is new", async () => {
  const app = await begin(LINES);
  await app.waitFor("label:The first line.");
  await app.press("label:Auto");
  await app.waitFor("label:The fourth line.", { timeout: 30000 });
  // Read lines are skipped the second time.
  await app.keyboard.press("escape");
  await app.press("Title screen");
  await app.press("Return");
  await app.waitFor("New game");
  await app.press("New game");
  await app.waitFor("label:The first line.");
  await app.press("label:Skip");
  await app.waitFor("label:The fourth line.", { timeout: 3000 });
});

test("a full-screen page keeps its earlier lines", async () => {
  const app = await begin("@mode nvl\n\nOnce there was a hill.\n\nOn it stood a lamp.\n\n@mode adv\n\nThat is all.");
  await app.waitFor("label:Once there was a hill.");
  await next(app);
  await app.waitFor("label:On it stood a lamp.");
  expect(app.shows("label:Once there was a hill.")).toBe(true);
  await next(app);
  await app.waitFor("label:That is all.");
  await app.waitUntil(() => !app.shows("label:Once there was a hill."));
});

test("values at the foot of the stage stand above the dialogue", async () => {
  const theme = { hud: { enabled: true, position: "bottom-left", items: [{ label: "Love", expr: "love" }] } };
  const app = await begin("**Rin**: Down here.", { params: { theme } });
  await app.clock!.runFor(1500);
  const value = app.layout("label:Love: 0")!;
  const line = app.layout("label:Down here.")!;
  expect(value.y > 300 && value.y + value.height < line.y).toBe(true);
});

test("missing art is a storyboard", async () => {
  const app = await begin('@bg post "A small post office at dusk"\n@show rin/shy\n\nQuiet.');
  await app.waitFor("A small post office at dusk");
  await app.waitFor("Turned away");
});

test("settings are kept", async () => {
  const app = await begin(LINES);
  await app.press("label:Config");
  await app.waitFor("Text speed");
  expect(app.shows("Voices by character")).toBe(false);
  await app.press("label:/^Skip unread text/");
  await app.press("label:Back to the story");
  await app.clock!.runFor(3000);
  const again = await play(LINES, { storage: app.storage() });
  await again.press("New game");
  await again.waitFor("label:The first line.");
  await again.press("label:Skip");
  await again.waitFor("label:The fourth line.", { timeout: 3000 });
});

test("a damaged profile is put away, and the player keeps the rest", async () => {
  const key = "com.example.test:profile";
  const damaged = JSON.stringify({ endings: 7, preferences: { text_speed: 0, bgm_volume: "loud" } });
  const app = await play(LINES, { storage: { [key]: damaged } });
  await app.waitFor("Some of your progress and settings could not be read. The rest is still here.");
  expect(app.storage()[`${key}:damaged`]).toBe(damaged);
  await app.press("New game");
  await app.waitFor("label:The first line.");
  await app.clock!.runFor(3000);
  expect(JSON.parse(app.storage()[key]!).preferences.text_speed).toBe(0);
  // It is told once.
  const again = await play(LINES, { storage: app.storage() });
  expect(again.shows("Some of your progress and settings could not be read. The rest is still here.")).toBe(false);
});

test("escape opens the menu, and closes what is open", async () => {
  const app = await play(LINES);
  await app.press("Settings");
  await app.waitFor("Text speed");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("Text speed"));
  await app.press("New game");
  await app.waitFor("label:The first line.");
  await app.keyboard.press("escape");
  await app.waitFor("Slot 1");
  await app.press("Title screen");
  await app.waitFor("Return to the title screen?");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("Return to the title screen?"));
  expect(app.shows("Slot 1")).toBe(true);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("Slot 1"));
  expect(app.shows("label:The first line.")).toBe(true);
});

test("a narrow window has everything too", async () => {
  // The width a phone's interface is laid out in, before it is scaled: selectors do not see through transforms.
  const app = await begin(LINES, { width: 640, height: 1384 });
  await app.waitFor("label:The first line.");
  await app.press("label:Save");
  await app.waitFor("label:Slot 1, empty");
  await app.press("role:tab[Settings]");
  await app.waitFor("Text speed");
  await app.press("label:Back to the story");
  await app.waitFor("label:The first line.");
});
