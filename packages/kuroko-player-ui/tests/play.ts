// How the tests play: the app of `game.tsx` at a scene, on a clock they move.

import { type App, open } from "nsh/test";

export interface PlayOptions {
  platform?: "windows" | "linux" | "web" | "android";
  storage?: Record<string, string>;
  /** What `game.tsx` takes beside the scene. */
  params?: object;
  width?: number;
  height?: number;
  /** What begins a new game, for a title screen of the game's own. */
  start?: string;
  /** What stands in for exports of NSH, as `open` takes it. */
  modules?: Record<string, Record<string, (...args: any[]) => unknown>>;
}

/** Opens the player at `scene`, on the title screen. */
export async function play(scene: string, more: PlayOptions = {}): Promise<App> {
  const { params, start = "New game", ...options } = more;
  const app = await open("./game.tsx", {
    clock: {},
    platform: "windows",
    width: 1280,
    height: 720,
    ...options,
    host: { params: { scene, ...params } },
  });
  await app.waitFor(start);
  return app;
}

/** Starts a new game and reads up to its first beat. */
export async function begin(scene: string, more: PlayOptions = {}): Promise<App> {
  const app = await play(scene, more);
  await app.press(more.start ?? "New game");
  return app;
}

/** Reads the line to its end, then goes on to the next beat. */
export async function next(app: App): Promise<void> {
  await app.clock!.runFor(3000);
  await click(app);
}

/** A click on the stage. */
export async function click(app: App): Promise<void> {
  await app.press("id:player", { position: { x: 640, y: 200 } });
  await app.clock!.runFor(50);
}

export const LINES = `
**Rin**: The first line.

**Rin**: The second line.

The third line, which nobody says.

The fourth line.
`;

export const MENU = `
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
