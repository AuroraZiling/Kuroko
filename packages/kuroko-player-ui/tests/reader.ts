import { type App, open } from "nsh/test";

/** A test must not play music in the room, nor wait for the typewriter. */
export const SETTINGS = { "app.kuroko.starter:profile": JSON.stringify({ preferences: { master_volume: 0, text_speed: 0 } }) };

/** Reads the starter game in the player. */
export class Reader {
  constructor(
    readonly app: App,
    /** Whether the platform draws anything: a headless run does not. */
    readonly draws: boolean,
  ) {}

  async shot(name: string): Promise<void> {
    if (this.draws) await this.app.screenshot(`.nsh/shots/${name}.png`);
  }

  /** Reads on until `selector` shows. */
  async until(selector: string): Promise<void> {
    for (let clicks = 0; clicks < 200; clicks++) {
      if (this.app.shows(selector)) return;
      await this.app.keyboard.press("space");
      await this.app.wait(30);
    }
    throw new Error(`${selector} never showed; there is: ${this.app.texts().join(" | ")}`);
  }

  /** Lets animations and the text run out, for a picture. */
  async settle(ms = 1600): Promise<void> {
    if (this.draws) await this.app.wait(ms);
  }
}

/** Opens the starter game. Where nothing is drawn, transitions and pauses do not take their time. */
export async function begin(): Promise<Reader> {
  const options = { platform: "windows", width: 1280, height: 720, storage: SETTINGS } as const;
  const quick = await open("../App.tsx", { ...options, clock: {} });
  await quick.waitFor("New game");
  const draws = await quick.screenshot().then(
    () => true,
    () => false,
  );
  if (!draws) return new Reader(quick, false);
  quick.dispose();
  const app = await open("../App.tsx", options);
  await app.waitFor("New game");
  return new Reader(app, true);
}
