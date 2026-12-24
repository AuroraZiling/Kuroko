import { type App, expect, open, test } from "nsh/test";

import { anchorOf, keepsOf, keptAt, rectOf, spotOf } from "../src/layout";
import type { Anchor, ThemeInfo } from "../src/runtime/protocol";
import matinee from "./themes/matinee.json";
import letter from "./themes/side-letter.json";

const SCENE = `
@bg hill

**Rin**: A line.

**Rin**: Which way?

@choice
- One -> @jump #rest
- Two -> @jump #rest

## rest
After it.
`;
const ASSETS = ["assets/bg/hill.png", "assets/bg/title.png"];
const root = `file:///${new URL("../../../templates/starter-game/", import.meta.url).href.replace(/^file:\/+/, "")}`;

const SIZES = { wide: { width: 1280, height: 720 }, narrow: { width: 640, height: 1280 } };

async function start(theme: object, shape: keyof typeof SIZES): Promise<App> {
  return open("./game.tsx", { clock: {}, reducedMotion: true, platform: "windows", ...SIZES[shape], host: { params: { scene: SCENE, theme, assets: ASSETS, root } } });
}

const shoot = (app: App, name: string) => app.screenshot(`.nsh/shots/${name}.png`).catch(() => {});

test("what is put somewhere keeps to what it is near", () => {
  const theme = (part: object) => ({ layout: { choices: part } }) as unknown as ThemeInfo;
  const room = { width: 1280, height: 720 };
  const size = { width: 400, height: 100 };
  const around = (x: number, y: number) => {
    const kept = keptAt({ x, y, ...size }, room);
    const { x: left, y: top } = rectOf(spotOf(theme({ ...kept, width: 400 }), "choices", { compact: false }, room), size, room);
    return { ...kept, back: [left, top] };
  };
  expect(around(40, 30)).toEqual({ anchor: "top-left", offset: [40, 30], back: [40, 30] });
  expect(around(780, 560)).toEqual({ anchor: "bottom-right", offset: [100, 60], back: [780, 560] });
  // Nearly in the middle is the middle.
  expect(around(445, 306)).toEqual({ anchor: "center", offset: [0, 0], back: [440, 310] });
  for (const anchor of ["top", "left", "center", "bottom-right"] as Anchor[]) expect(anchorOf(keepsOf(anchor))).toBe(anchor);
});

for (const [name, theme] of Object.entries({ matinee, letter })) {
  for (const shape of ["wide", "narrow"] as const) {
    test(`the layout of ${name} is right in a ${shape} window`, async () => {
      const { width, height } = SIZES[shape];
      const app = await start(theme, shape);
      const inside = (selector: string) => {
        const box = app.layout(selector)!;
        expect(box.x).toBeGreaterThan(-1);
        expect(box.x + box.width).toBeLessThan(width + 1);
        expect(box.y).toBeGreaterThan(-1);
        expect(box.y + box.height).toBeLessThan(height + 1);
        return box;
      };
      await app.clock!.runFor(900);
      await app.waitFor("New game");
      await shoot(app, `screens-${name}-${shape}-title`);
      const [title, first] = [inside("role:header"), inside("New game")];
      expect(title.y + title.height).toBeLessThan(first.y + 1);
      if (name === "matinee") expect(Math.abs(title.x + title.width / 2 - width / 2)).toBeLessThan(2);
      await app.press("New game");
      await app.waitFor("label:A line.");
      await app.clock!.runFor(1000);
      await shoot(app, `screens-${name}-${shape}-line`);
      const line = inside("label:A line.");
      if (name === "letter" && shape === "wide") expect(line.x + line.width).toBeLessThan(640);
      await app.press("id:player", { position: { x: width / 2, y: 20 } });
      await app.waitFor("label:Which way?");
      await app.clock!.runFor(1000);
      if (app.layout("label:One") === null) await app.press("id:player", { position: { x: width / 2, y: 20 } });
      await app.waitFor("label:One");
      await app.clock!.runFor(1000);
      await shoot(app, `screens-${name}-${shape}-choice`);
      const [one, prompt] = [inside("label:One"), inside("label:Which way?")];
      inside("label:Two");
      // Over the words, or beside them.
      expect(one.y + one.height < prompt.y || one.x > prompt.x + prompt.width).toBe(true);
      await app.keyboard.press("Escape");
      await app.clock!.runFor(1000);
      await shoot(app, `screens-${name}-${shape}-menu`);
    });
  }
}
