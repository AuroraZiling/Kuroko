import { type App, expect, open, test } from "nsh/test";

import { parts } from "../src/story/BoxPicture";

const SCENE = `
**Rin**: A line.

@choice
- One -> @jump #rest
- Two -> @jump #rest

## rest
After it.

@ending over "Over"
`;

// On Windows the address comes without its scheme.
const root = `file:///${new URL("./stage/", import.meta.url).href.replace(/^file:\/+/, "")}`;

async function start(theme: object, assets: string[] = []): Promise<App> {
  const app = await open("./game.tsx", {
    clock: {},
    platform: "windows",
    width: 1280,
    height: 720,
    host: { params: { scene: SCENE, theme, assets, ...(assets.length > 0 ? { root } : {}) } },
  });
  await app.press("New game");
  await app.waitFor("label:A line.");
  await app.clock!.runFor(4000);
  return app;
}

/** Goes on with a press where no box is. */
async function next(app: App): Promise<void> {
  await app.press("id:player", { position: { x: 640, y: 700 } });
  await app.clock!.runFor(1000);
}

test("a picture keeps its edges and stretches between them", () => {
  expect(parts(100, 20, 400, 10)).toEqual([
    [0, 20, 0, 10],
    [20, 60, 10, 380],
    [80, 20, 390, 10],
  ]);
  // Less room than its edges take: they share it.
  expect(parts(100, 20, 16, 10)).toEqual([
    [0, 20, 0, 8],
    [80, 20, 8, 8],
  ]);
  // A slice of more than half leaves something to stretch.
  expect(parts(10, 50, 100, 5)).toEqual([
    [0, 4, 0, 5],
    [4, 2, 5, 90],
    [6, 4, 95, 5],
  ]);
});

test("a game's own pictures and places take those of the preset", async () => {
  const box = { image: "assets/box.png", slice_px: 24 };
  const theme = {
    preset: "paper-novel",
    dialogue: { position: "top", width_px: 900 },
    boxes: { dialogue: box, choice: { ...box, edge_px: 12 }, nameplate: { image: "lost" } },
    hud: { enabled: true, position: "top-left", items: [{ label: "Love", expr: "love" }] },
  };
  const app = await start(theme, ["assets/box.png"]);
  await app.screenshot(".nsh/shots/theme-box.png").catch(() => {});
  const line = app.layout("label:A line.")!;
  // At the top, and the values make way for it.
  expect(line.y).toBeLessThan(150);
  expect(line.width).toBeLessThan(900);
  expect(app.layout("label:Love: 0")!.y).toBeGreaterThan(line.y + 80);
  await next(app);
  // The menu has what is left of the stage.
  await app.waitFor("label:One");
  await app.screenshot(".nsh/shots/theme-choice.png").catch(() => {});
  expect(app.layout("label:One")!.y).toBeGreaterThan(line.y + 80);
  await app.press("label:Two");
  await app.waitFor("label:After it.");
});

test("a box in the middle makes way for a menu", async () => {
  const app = await start({ dialogue: { position: "center" } });
  const middle = app.layout("label:A line.")!.y;
  expect(middle).toBeGreaterThan(200);
  expect(middle).toBeLessThan(460);
  await next(app);
  await app.waitFor("label:One");
  expect(app.layout("label:A line.")!.y).toBeLessThan(150);
});
