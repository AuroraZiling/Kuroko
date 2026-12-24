import { type App, expect, test } from "nsh/test";

import type { PadButton } from "../src/pad/buttons";
import { nearest, type Rect } from "../src/ui/reach";
import { begin, play } from "./play";

const STORY = `
---
title: Dusk
---
## start
**Rin**: The first line.

**Rin**: The second line.
@choice
- Sit down -> @jump #sit
- Not now [disabled_if: true] -> @jump #sit
- Go home -> @jump #sit

## sit
@call ui:Sign() -> name

**Rin**: Hello, {{name}}.

@ending done "Tea at Last"
`.trimStart();

/** Presses buttons of a controller, one after another. */
async function press(app: App, ...buttons: PadButton[]): Promise<void> {
  for (const button of buttons) {
    await app.host.send("pad", { type: "down", button, repeat: false, family: "xbox" });
    await app.host.send("pad", { type: "up", button });
    await app.clock!.runFor(700);
  }
}

test("a story is played with a controller alone, from the title to an ending", async () => {
  const app = await play(STORY, { params: { listening: true } });
  // Nothing says how to leave a window until there is a hand that cannot close it.
  expect(app.shows("Quit")).toBe(false);
  await press(app, "down");
  await app.waitFor("Quit");
  await press(app, "south");
  await app.waitFor("label:The first line.");
  await app.clock!.runFor(3000);
  await press(app, "south");
  await app.waitFor("label:The second line.");
  await app.clock!.runFor(3000);
  // Back a line and on again.
  await press(app, "left_shoulder");
  await app.waitFor("label:The first line.");
  await press(app, "south");
  await app.clock!.runFor(3000);
  await press(app, "south");
  await app.waitFor("label:Sit down");
  // It is at the first, and passes over the one that cannot be chosen.
  await press(app, "down", "south");
  await app.waitFor("Sign here");
  await app.clock!.runFor(1000);
  await press(app, "down");
  await app.waitFor("[Pad]");
  await press(app, "south");
  await app.waitFor("label:Hello, Pad.");
  await app.clock!.runFor(3000);
  await press(app, "south");
  await app.waitFor("Tea at Last");
  await app.clock!.runFor(3000);
  await press(app, "down", "south");
  await app.waitFor("New game");
  await app.clock!.runFor(1000);
  await press(app, "down", "down", "down", "down", "down", "down", "south");
  await app.waitUntil(() => app.texts("id:heard")[0]?.endsWith("quit") ?? false);
});

test("the signs are those of the controller, and one that is gone stops what runs by itself", async () => {
  const app = await begin(STORY);
  await app.waitFor("label:The first line.");
  await press(app, "north");
  await app.waitFor("Y");
  await app.host.send("pad", { type: "down", button: "up", repeat: false, family: "playstation" });
  await app.waitFor("L2");
  expect(app.shows("Y")).toBe(false);
  await app.host.send("pad", { type: "lost" });
  await app.waitFor("The controller is no longer connected.");
  await app.waitUntil(() => !app.shows("L2"));
  // The keyboard and the mouse take over as they come.
  await press(app, "up");
  await app.waitFor("LT");
  await app.keyboard.press("Tab");
  await app.waitUntil(() => !app.shows("LT"));
});

test("the menu saves and loads with a controller", async () => {
  const app = await play(STORY);
  await press(app, "down", "south");
  await app.waitFor("label:The first line.");
  await press(app, "start");
  await app.waitFor("id:hints");
  await app.waitFor("Save here");
  // From the pages to the slots, and into the first.
  await press(app, "right", "down", "south");
  await app.waitFor("Saved");
  await press(app, "right_shoulder");
  await app.waitFor("role:header[Load]");
  await press(app, "east");
  await app.waitUntil(() => !app.shows("id:hints"));
  await app.clock!.runFor(3000);
  await press(app, "south");
  await app.waitFor("label:The second line.");
  await press(app, "start", "right_shoulder", "right", "down", "south");
  await app.waitFor("Load this save?");
  await press(app, "east");
  await app.waitUntil(() => !app.shows("Load this save?"));
  await press(app, "south");
  await app.waitFor("Load this save?");
  await press(app, "right", "south");
  await app.waitFor("label:The first line.");
});

test("the settings change what a button does", async () => {
  const app = await play(STORY);
  await press(app, "down", "south");
  await app.waitFor("label:The first line.");
  await press(app, "start", "right_shoulder", "right_shoulder", "right_shoulder");
  await app.waitFor("role:header[Settings]");
  await app.waitFor("Controller");
  await app.press("role:button[Hide the interface] >> nth=0");
  await press(app, "right_trigger");
  await press(app, "start");
  await app.waitFor("Hide");
  await press(app, "right_trigger");
  await app.waitUntil(() => !app.shows("Rin"));
  await press(app, "east");
  await app.waitFor("Rin");
});

test("the next control in a direction", () => {
  const at = (x: number, y: number, width = 100, height = 40): Rect => ({ x, y, width, height });
  // A rail at the left, tabs over a grid at the right.
  const rail = [at(0, 100), at(0, 150), at(0, 200)];
  const tabs = [at(200, 40, 40), at(250, 40, 40)];
  const grid = [at(200, 100, 200, 150), at(420, 100, 200, 150), at(200, 270, 200, 150), at(420, 270, 200, 150)];
  const all = [...rail, ...tabs, ...grid];
  const next = (from: Rect, way: "up" | "down" | "left" | "right") => {
    const others = all.filter((rect) => rect !== from);
    const found = nearest(from, others, way);
    return found < 0 ? -1 : all.indexOf(others[found]!);
  };
  expect(next(rail[0]!, "down")).toBe(1);
  expect(next(rail[0]!, "right")).toBe(5);
  // Nothing is straight under the last, so it is what comes nearest to that.
  expect(next(rail[2]!, "down")).toBe(7);
  expect(next(grid[2]!, "down")).toBe(-1);
  expect(next(grid[0]!, "right")).toBe(6);
  expect(next(grid[0]!, "down")).toBe(7);
  expect(next(grid[3]!, "left")).toBe(7);
  expect(next(grid[3]!, "up")).toBe(6);
  expect(next(grid[0]!, "up")).toBe(4);
  expect(next(grid[0]!, "left")).toBe(1);
  expect(next(tabs[0]!, "down")).toBe(5);
});
