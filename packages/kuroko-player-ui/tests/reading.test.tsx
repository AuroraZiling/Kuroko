import { signal } from "nsh";
import { type App, expect, test } from "nsh/test";

import type { Player } from "../src/player";
import { useReel } from "../src/story/reel";
import type { Typewriter } from "../src/typewriter";
import { begin, click, LINES, MENU, next, play } from "./play";

const LONG = "The lamp by the door had been burning since the afternoon, and nobody had thought of putting it out. ".repeat(6).trim();

/** The settings page, as over the story. */
async function settings(app: App): Promise<void> {
  await app.press("label:Config");
  await app.waitFor("Text speed");
}

/** Settings that a player made before the app opened. */
const kept = (preferences: object) => ({ "com.example.test:profile": JSON.stringify({ preferences }) });

/** The size of the letters of what `selector` names. */
const size = (app: App, selector: string) => app.spanStyle(selector).fontSize;

test("a player reads in their own size and font", async () => {
  const theme = { typography: { reader_fonts: ["serif", "mono"] } };
  const app = await begin(LINES, { params: { theme } });
  await app.waitFor("label:The first line.");
  const line = "id:player >> text:/^The first/";
  const before = size(app, line);
  await settings(app);
  await app.press("label:Font");
  await app.press("Serif");
  await app.drag("label:Text size", { x: 40, y: 0 });
  await app.waitFor("135%");
  // The sample shows both.
  expect(size(app, "label:/^The rain had stopped/ >> text:/^The rain/")).toBeCloseTo(before * 1.35, 1);
  await app.press("label:Back to the story");
  await app.waitUntil(() => !app.shows("role:dialog"));
  expect(size(app, line)).toBeCloseTo(before * 1.35, 1);
  expect(app.spanStyle(line).fontFamily).toContain("serif");

  const again = await play(LINES, { storage: app.storage(), params: { theme } });
  await again.press("New game");
  await again.waitFor("label:The first line.");
  expect(size(again, line)).toBeCloseTo(before * 1.35, 1);
});

test("a line that is too long for its box moves up in it", () => {
  // Ten rows of a hundred points, of which four fit.
  const written = signal(0);
  const typed = { units: { length: 100 }, written } as unknown as Typewriter;
  const line = signal<Typewriter | null>(typed);
  let turn = () => false;
  const player = { line, addReel: (made: () => boolean) => ((turn = made), () => {}) } as unknown as Player;
  const reel = useReel(player, { room: () => 400, step: () => 100 });
  reel.measure(350);
  expect([reel.over(), reel.passed(), reel.more(), turn()]).toEqual([0, 0, false, false]);
  reel.measure(1000);
  expect([reel.over(), reel.passed(), reel.more()]).toEqual([600, 0, true]);
  // It follows what is written, by whole rows, with the row that is written in sight.
  const at: number[] = [];
  for (let n = 1; n <= 100; n++) {
    written.set(n);
    at.push(reel.passed());
    expect(n * 10 - reel.passed()).toBeLessThan(401);
  }
  expect([...new Set(at)]).toEqual([0, 100, 200, 300, 400, 500, 600]);
  expect(reel.more()).toBe(false);
  // What showed at once is turned by the screenful, less a row to go on from.
  line.set({ units: { length: 100 }, written: signal(0) } as unknown as Typewriter);
  expect([reel.passed(), turn(), reel.passed(), turn(), reel.passed(), turn()]).toEqual([0, true, 300, true, 600, false]);
  // A menu answers a line that was read.
  line.set(null);
  expect([reel.passed(), turn()]).toEqual([600, false]);
});

test("a long line that shows at once is read by the screenful", async () => {
  for (const [width, height, text_speed] of [
    [1280, 720, 0],
    [1280, 720, 2000],
    [640, 1384, 0],
  ] as const) {
    const app = await begin(`${LONG}\n\nAfter.`, { width, height, storage: kept({ text_scale: 2, text_speed }) });
    await app.waitFor("label:/^The lamp/");
    // Written, all of it was in sight: one press goes on.
    await app.clock!.runFor(3000);
    let presses = 0;
    for (; presses < 9 && !app.shows("label:After."); presses++) {
      await app.press("id:player", { position: { x: 300, y: 60 } });
      await app.clock!.runFor(300);
    }
    if (text_speed === 0) expect(presses).toBeGreaterThan(1);
    else expect(presses).toBe(1);
    await app.waitFor("label:After.");
  }
});

test("more options than fit can be scrolled to", async () => {
  const options = Array.from({ length: 6 }, (_, i) => `- ${LONG.slice(0, 120)} ${i}. -> @jump #end`).join("\n");
  const app = await begin(`**Rin**: Which one?\n\n@choice\n${options}\n\n## end\nOver.`, { storage: kept({ text_scale: 2 }) });
  await next(app);
  const last = () => app.layout("label:/ 5\\.$/")!;
  await app.waitFor("label:/ 5\\.$/");
  expect(last().y + last().height).toBeGreaterThan(400);
  await app.keyboard.press("up");
  await app.clock!.runFor(500);
  expect(last().y + last().height).toBeLessThan(720);
  await app.keyboard.press("enter");
  await app.waitFor("label:Over.");
});

test("the look of the letters costs no layout while they are written", async () => {
  const theme = { typography: { shadow: { color: "rgba(0, 0, 0, 0.8)" }, outline: { color: "#000000", width: 2 } } };
  const app = await begin(`**Rin**: ${LONG}`, { params: { theme } });
  await app.clock!.runFor(600);
  const before = app.workCounts();
  await app.clock!.runFor(1500);
  const after = app.workCounts();
  expect(after.commits).toBeGreaterThan(before.commits);
  expect(after.textMeasures).toBe(before.textMeasures);
  expect(after.layouts).toBe(before.layouts);
  // Who listens to the line hears it once.
  expect(app.count("label:/^The lamp/")).toBe(1);
});

test("what was read before has its color, where the theme has one", async () => {
  const read = "#94a3b8ff";
  const color = (app: App, text: string) => app.spanStyle(`id:player >> text:${text}`).color;
  for (const theme of [{ tokens: { read_text: "#94a3b8" } }, {}]) {
    const marks = "tokens" in theme;
    const app = await begin(MENU, { params: { theme } });
    await app.waitFor("label:Which one?");
    const fresh = color(app, "/^Which one/");
    expect(fresh).not.toBe(read);
    await next(app);
    await app.press("label:The red one");
    await app.waitFor("label:You took the red one.");
    await app.keyboard.press("shift+pageup");
    await app.waitFor("label:The red one");
    expect(color(app, "/^Which one/")).toBe(marks ? read : fresh);
    expect(color(app, "/^The red one/") === color(app, "/^The blue one/")).toBe(!marks);
    expect(app.accessibility("label:The red one")!.description ?? "").toBe(marks ? "Chosen before" : "");

    // They are the player's, not the story's.
    const again = await begin(MENU, { params: { theme }, storage: app.storage() });
    await again.waitFor("label:Which one?");
    await again.clock!.runFor(3000);
    expect(color(again, "/^Which one/")).toBe(marks ? read : fresh);
  }
});

test("a key can be changed, and changed back", async () => {
  // A headless app hears keys as a view does only where it plays Linux.
  const app = await begin(LINES, { platform: "linux" });
  await app.waitFor("label:The first line.");
  await settings(app);
  await app.press("label:Go back a line");
  await app.keyboard.press("x");
  // Two actions on one key are pointed out, and one that the system or the menu keeps is not taken.
  await app.press("role:dialog >> label:Skip");
  await app.keyboard.press("a");
  await app.waitFor("Also used for: Auto mode");
  await app.press("role:dialog >> label:Hide the interface");
  await app.keyboard.press("enter");
  await app.waitFor("Enter cannot be changed");
  // The first leaves the field, the second the menu.
  await app.keyboard.press("escape");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("role:dialog"));

  await next(app);
  await app.waitFor("label:The second line.");
  await app.keyboard.press("pageup");
  await app.clock!.runFor(300);
  expect(app.shows("label:The second line.")).toBe(true);
  await app.keyboard.press("x");
  await app.waitFor("label:The first line.");

  const again = await play(LINES, { platform: "linux", storage: app.storage() });
  await again.press("Settings");
  await again.waitFor("Text speed");
  await again.press("Restore the usual keys");
  await again.waitUntil(() => !again.shows("Also used for: Auto mode"));
  await again.keyboard.press("escape");
  await again.press("New game");
  await again.waitFor("label:The first line.");
  await next(again);
  await again.keyboard.press("pageup");
  await again.waitFor("label:The first line.");
});


for (const platform of ["web", "android"] as const) {
  test(`the story and the settings need no window (${platform})`, async () => {
    const app = await begin(LINES, { platform });
    await app.press("label:Config");
    await app.waitFor("label:Text size");
    expect(app.shows("Full screen")).toBe(false);
    await app.press("label:Back to the story");
    await app.waitFor("label:The first line.");
  });
}
