// The graphics card and the views draw the same stage. Both renderers read the
// same snapshots; what differs is measured on a real platform:
// `nsh test tests/stage.test.tsx --target windows --headless`, which also saves
// the pictures in `.nsh/shots/`. Without one nothing is drawn, and the views
// stand in for the graphics card.

import { type App, expect, open, test } from "nsh/test";
import { inflateSync } from "zlib";

import type { CharacterSnapshot, StageSnapshot, StageState } from "../src/index";

// On Windows the address comes without its scheme.
const ROOT = `file:///${new URL("./stage/", import.meta.url).href.replace(/^file:\/+/, "")}`;
const [WIDTH, HEIGHT] = [480, 270];

const person = (id: string, over: Partial<CharacterSnapshot>): CharacterSnapshot => ({
  id,
  name: id,
  color: "#f472b6",
  expression: "normal",
  placeholder: null,
  layers: ["body.png", "face.png"],
  facing: "right",
  x: 0.5,
  y: 1,
  anchor_x: 0.5,
  anchor_y: 1,
  scale: 1,
  flip: false,
  brightness: 1,
  speaking: false,
  z: 0,
  ...over,
});

const stage = (over: Partial<StageSnapshot>): StageState => ({
  snapshot: {
    width: 1920,
    height: 1080,
    fit_mode: "letterbox",
    backdrop: { kind: "bg", key: "sea", description: null, path: "sea.png" },
    video: null,
    characters: [],
    camera: { zoom: 1, x: 0, y: 0 },
    effects: [],
    ...over,
  },
  cues: [],
  instant: true,
});

const two = [person("rin", { x: 0.3, brightness: 0.72, flip: true }), person("haru", { x: 0.7, scale: 1.02, speaking: true, z: 1 })];

/** Each stage, and how far apart its two pictures may be: on average, and the share of places that differ visibly. */
const STAGES: [name: string, state: StageState, mean: number, visible: number][] = [
  ["pictures", stage({ characters: two }), 1, 0.01],
  ["camera", stage({ characters: two, camera: { zoom: 1.6, x: -0.12, y: -0.08 } }), 1, 0.01],
  [
    "storyboard",
    stage({
      backdrop: { kind: "bg", key: "post_office", description: "Small hilltop post office, late afternoon light", path: null },
      characters: [
        person("Rin", { x: 0.3, layers: [], placeholder: "Work apron over a school shirt", brightness: 0.72 }),
        person("Haru", { x: 0.7, layers: [], placeholder: "Navy uniform, cap in hand", color: "#38bdf8" }),
      ],
    }),
    2,
    0.03,
  ],
  ["props", stage({ characters: two, props: [person("prop:card", { prop: true, layers: ["face.png"], y: 0.4, anchor_y: 0.5, scale: 0.4, z: 2 })] }), 1, 0.01],
  [
    "storyboard-props",
    stage({
      characters: [person("Rin", { x: 0.2, layers: [], outfit: "uniform", pose: "lean" })],
      props: [
        person("prop:lantern", { prop: true, name: "lantern", expression: "", layers: [], placeholder: "A paper lantern, still lit", x: 0.45, y: 0.4, anchor_y: 0.5, scale: 0.45, z: 1 }),
        person("prop:letter", { prop: true, name: "letter", expression: "", layers: [], x: 0.8, y: 0.5, anchor_y: 0.5, scale: 0.6, z: 2 }),
      ],
    }),
    2,
    0.03,
  ],
  ["film", stage({ characters: two, effects: [{ name: "sepia", intensity: 0.8 }, { name: "vignette", intensity: 1 }] }), 1.5, 0.01],
  ["blur", stage({ characters: two, effects: [{ name: "blur", intensity: 0.6 }] }), 3, 0.05],
  [
    "own-effects",
    stage({ characters: two, effects: [{ name: "sepia", intensity: 0.4 }, { name: "ripple", intensity: 1 }, { name: "night", intensity: 0.7 }] }),
    2,
    0.03,
  ],
  ["cover", stage({ width: 1440, height: 1080, fit_mode: "cover_safe", characters: two }), 1, 0.01],
];

const program = (shade: string) => `struct Uniforms { @size(16) amount: f32 } fn shade(uv: vec2f) -> vec4f { ${shade} }`;

/** What a game's own effects are, as the player gets them. */
const EFFECTS = {
  night: program("let c = sample_content(uv); return vec4f(mix(c.rgb, c.rgb * vec3f(0.3, 0.4, 0.8), uniforms.amount), c.a);"),
  ripple: program("return sample_content(uv + vec2f(sin(uv.y * 40.0), 0.0) * 0.02 * uniforms.amount);"),
};

/** One call may only take so long: the work on a picture is done some rows at a time. */
const ROWS = 48;
const breath = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

/** The pixels of a PNG of 8 bits a channel, as an app's picture is. */
async function pixels(png: Uint8Array): Promise<{ width: number; height: number; channels: number; data: Uint8Array }> {
  const view = new DataView(png.buffer, png.byteOffset, png.byteLength);
  const [width, height] = [view.getUint32(16), view.getUint32(20)];
  const channels = png[25] === 6 ? 4 : 3;
  const parts: Uint8Array[] = [];
  for (let at = 8; at < png.length; at += view.getUint32(at) + 12) {
    const type = String.fromCharCode(...png.subarray(at + 4, at + 8));
    if (type === "IDAT") parts.push(png.subarray(at + 8, at + 8 + view.getUint32(at)));
  }
  const packed = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
  parts.reduce((at, part) => (packed.set(part, at), at + part.length), 0);
  const raw = inflateSync(packed);
  const row = width * channels;
  const data = new Uint8Array(row * height);
  for (let y = 0; y < height; y++) {
    if (y % ROWS === 0) await breath();
    const filter = raw[y * (row + 1)]!;
    const [from, to] = [y * (row + 1) + 1, y * row];
    for (let x = 0; x < row; x++) {
      const left = x < channels ? 0 : data[to + x - channels]!;
      const up = y === 0 ? 0 : data[to + x - row]!;
      let guess = 0;
      if (filter === 1) guess = left;
      else if (filter === 2) guess = up;
      else if (filter === 3) guess = (left + up) >> 1;
      else if (filter === 4) {
        const corner = x < channels || y === 0 ? 0 : data[to + x - row - channels]!;
        const [a, b, c] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)];
        guess = a <= b && a <= c ? left : b <= c ? up : corner;
      }
      data[to + x] = raw[from + x]! + guess;
    }
  }
  return { width, height, channels, data };
}

/** How far the left half of the picture is from its right half. */
async function apart(png: Uint8Array): Promise<{ mean: number; visible: number }> {
  const { width, channels, data } = await pixels(png);
  const half = width / 2;
  const height = Math.floor((half * HEIGHT) / WIDTH);
  let sum = 0;
  let visible = 0;
  for (let y = 0; y < height; y++) {
    if (y % ROWS === 0) await breath();
    for (let x = 0; x < half; x++) {
      const a = (y * width + x) * channels;
      const b = a + half * channels;
      let far = 0;
      for (let i = 0; i < 3; i++) far = Math.max(far, Math.abs(data[a + i]! - data[b + i]!));
      sum += far;
      if (far > 24) visible++;
    }
  }
  return { mean: sum / (half * height), visible: visible / (half * height) };
}

/** Both stages at the first of `states`, and whether anything is drawn: without a window it is not. */
async function show(states: StageState[]): Promise<{ app: App; draws: boolean }> {
  const app = await open("./stage.tsx", {
    platform: "windows",
    width: WIDTH * 2,
    height: HEIGHT + 40,
    host: { params: { root: ROOT, states, effects: EFFECTS, width: WIDTH, height: HEIGHT } },
  });
  const draws = await app.screenshot().then(
    () => true,
    () => false,
  );
  // One on the left; on the right only where the graphics card draws nothing.
  await app.waitUntil(() => app.count("id:stage-views") === (draws ? 1 : 2));
  return { app, draws };
}

test("both renderers draw the same stage", async () => {
  const { app, draws } = await show(STAGES.map(([, state]) => state));
  const found: string[] = [];
  for (const [i, [name, , mean, visible]] of STAGES.entries()) {
    if (i > 0) await app.press("label:Next");
    await app.waitFor(`Stage ${i + 1}`);
    if (!draws) continue;
    await app.wait(700);
    expect(app.count("id:stage-views")).toBe(1);
    const far = await apart(await app.screenshot(`.nsh/shots/stage-${name}.png`));
    const said = `${name}: ${far.mean.toFixed(2)} on average, ${(far.visible * 100).toFixed(2)}% visible`;
    console.log(said);
    if (far.mean > mean || far.visible > visible) found.push(said);
  }
  expect(found).toEqual([]);
}, 120_000);

test("a mask leads the change to another place", async () => {
  const night = stage({ backdrop: { kind: "bg", key: "night", description: null, path: "night.png" } });
  // Long, as each step of a test waits up to two seconds for the stage to stand still.
  const change = { cue: "backdrop", transition: "rule", mask: "wipe.png", duration_ms: 20_000 } as const;
  const { app, draws } = await show([night, { ...stage({}), cues: [change], instant: false }]);
  if (!draws) return;
  await app.press("label:Next");
  const { width, channels, data } = await pixels(await app.screenshot(".nsh/shots/stage-rule.png"));
  /** Whether a place on the right stage, from 0 to 1, is still the green of the night. */
  const isNight = (x: number) => {
    const at = (Math.round(width * (0.5 + x / 2)) + 20 * width) * channels;
    return data[at + 1]! > data[at]! + 60 && data[at + 1]! > data[at + 2]! + 60;
  };
  // The mask is dark on the left.
  expect([isNight(0.03), isNight(0.97)]).toEqual([false, true]);
}, 60_000);
