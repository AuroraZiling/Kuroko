import { mkdir, readFile } from "fs/promises";
import { type App, afterEach, expect, test } from "nsh/test";

import { TABLES } from "../src/words";
import { contents, openBand, type Opened, openStudio, pause, picture, said, until } from "./game";

let studio: Opened;
afterEach(async () => {
  const { app } = studio;
  // What was looked for has the index of the words open, which goes as the game is closed.
  if (app.shows("The Midnight Band") && app.shows("role:tab")) {
    await app.press("The Midnight Band >> nth=0");
    const close = ["Close the game", TABLES["zh-CN"]["Close the game"]!, TABLES.ja["Close the game"]!];
    await app.press(close.find((words) => app.shows(words))!);
    await app.waitUntil(() => !app.shows("role:tab"));
  }
  await studio.end();
});

const FILE = "scenes/night3.scene.md";
const CALL = "@call ui:Tuner(night=3) -> heard";
const TUNER = {
  id: "ui:Tuner",
  kind: "ui",
  name: "Tuner",
  description: "The green receiver. What it stays on is what is heard.",
  module: "./Tuner.tsx",
  args_schema: {
    night: { type: "int", editor: { label: "Night", options: [1, 2, { value: 3, label: "The third" }, 4] } },
    note: { type: "string", optional: true, editor: { label: "Note", control: "multiline", help: "Below the dial." } },
    guest: { type: "character", optional: true, editor: { label: "Who listens" } },
    gain: { type: "float", optional: true, editor: { control: "slider", min: 0, max: 1, step: 0.1, advanced: true } },
    glow: { type: "bool", optional: true, editor: { label: "Glows", advanced: true } },
  },
  returns_schema: { type: "string" },
  results: ["numbers", "ship", "music", "static"].map((value) => ({ value, name: { numbers: "The numbers", ship: "The ship", music: "The orchestra", static: "Noise" }[value]! })),
};

/** Declares the radio of the game as a component of its own, as somebody does in another program. */
async function declare(component: object): Promise<void> {
  await studio.write("ui/Tuner/component.json", JSON.stringify(component, null, 2));
}
async function asComponent(component: object = TUNER): Promise<void> {
  await mkdir(`${studio.folder}/ui/Tuner`, { recursive: true });
  await studio.write("ui/Tuner/Tuner.tsx", await readFile(`${studio.folder}/ui/Tuner.tsx`, "utf8"));
  await declare(component);
  await studio.write("ui/extensions.json", JSON.stringify({ components: ["./Tuner/component.json"] }));
}
/** Puts the caret at the line with these words. */
async function goTo(app: App, words: string): Promise<void> {
  await app.keyboard.press("mod+k");
  await app.waitFor("role:dialog >> label:Find anything");
  await app.type("role:dialog >> label:Find anything", words);
  await app.waitUntil(() => app.texts("role:dialog >> label:What was found >> text:/\\S/").length > 0);
  await app.wait(200);
  await app.keyboard.press("Enter");
  await app.waitUntil(() => !app.shows("role:dialog"));
}
/** Opens the copy of the game with the radio as a component, at the call of the third night. */
async function atTheCall(app: App): Promise<void> {
  await app.waitFor("label:Scene");
  await asComponent();
  await goTo(app, "At two she goes to sleep");
  await app.waitFor("label:/^Call: Tuner/");
  await app.press("label:/^Call: Tuner/");
  await app.waitFor("label:Simulate result");
}
async function saved(file = FILE): Promise<string> {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(file);
}
const choose = async (label: string, option: string) => {
  await studio.app.press(`label:${label}`);
  await studio.app.press(option);
};

test("a screen of the game's own is asked for in its own words", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await atTheCall(app);
  await picture(app, "component-card");
  const before = await studio.read(FILE);
  await choose("Night", "2");
  expect(await saved()).toBe(before.replace(CALL, "@call ui:Tuner(night=2) -> heard"));
  // It is taken back as one step, to the letter.
  await app.keyboard.press("mod+z");
  expect(await saved()).toBe(before);
});

test("each result is tried on the stage, and nothing is written", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await atTheCall(app);
  const before = await contents(studio.folder);
  for (const [name, changes, words] of [
    ["The orchestra", ["trust.sena"], "the same dance as on the first night"],
    ["The numbers", ["pages", "trust.vesper"], "Six point one at the bar"],
    ["The ship", ["trust.iwao"], "When they switch you off"],
    ["Noise", [], "Noise, from one end to the other"],
  ] as const) {
    await app.press(`label:Simulate ${name}`);
    await app.waitUntil(() => said(app).includes(words));
    // It stays, though the caret is still at the call.
    await app.wait(600);
    expect(said(app)).toContain(words);
    const changed = app.texts("label:Simulate result >> text:/→/");
    expect(changed.map((line) => line.split(":")[0]).filter((path) => path !== "heard")).toEqual([...changes]);
    for (const line of changed.filter((line) => !line.startsWith("heard"))) {
      const [, from, to] = /: (\d+) → (\d+)$/.exec(line)!;
      expect(Number(to)).toBe(Number(from) + 1);
    }
  }
  await app.press("label:Simulate The orchestra");
  await app.waitUntil(() => said(app).includes("the same dance"));
  await picture(app, "component-simulated");
  await app.press("Back to the call");
  await app.waitUntil(() => said(app).includes("Continue"));
  expect(app.texts("label:Simulate result >> text:/→/")).toEqual([]);
  expect(await contents(studio.folder)).toEqual(before);
});

test("a value, a variable and a calculation are three things, and only the chosen argument changes", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await app.waitFor("label:Scene");
  const odd = "@call ui:Tuner( night = min(pages+1, 4),note=\"a, (b\" ) -> heard";
  const text = (await studio.read(FILE)).replace(CALL, odd);
  await studio.write(FILE, text);
  await atTheCall(app);
  const now = async (call: string) => expect(await saved()).toBe(text.replace(odd, call));
  // What is worked out shows as it is written, and stays that way while something else is chosen.
  expect(app.value("label:Night, worked out")).toBe("min(pages+1, 4)");
  await choose("Who listens", "Sena");
  await now("@call ui:Tuner( night = min(pages+1, 4),note=\"a, (b\", guest=\"sena\" ) -> heard");
  // A variable of the type that fits takes the place of the calculation.
  await choose("How Night is given", "What a variable holds");
  await app.press("label:Night, a variable");
  expect(app.shows("role:option >> trust.sena")).toBe(true);
  expect(app.shows("role:option >> heard")).toBe(false);
  await app.press("role:option >> pages");
  await now("@call ui:Tuner( night=pages,note=\"a, (b\", guest=\"sena\" ) -> heard");
  await choose("How Night is given", "A fixed value");
  await choose("Night", "The third");
  await choose("How Note is given", "Do not give it");
  await now("@call ui:Tuner( night=3, guest=\"sena\" ) -> heard");
  // What is needed now and then only is in the fold.
  await app.press("label:/^More/");
  await app.press("label:Glows");
  await now("@call ui:Tuner( night=3, guest=\"sena\", glow=true ) -> heard");
  await app.press("label:Keep the result nowhere");
  await now("@call ui:Tuner( night=3, guest=\"sena\", glow=true )");
  await picture(app, "component-more");
});

test("the card follows the declaration, and says what does not fit it", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await atTheCall(app);
  const before = await studio.read(FILE);
  const { note: _note, ...args_schema } = TUNER.args_schema;
  await declare({ ...TUNER, name: "Receiver", args_schema: { ...args_schema, night: { type: "int", editor: { label: "Which night", control: "slider", min: 1, max: 4 } } } });
  await until(app, () => app.shows("label:Which night") && !app.shows("label:Note"));
  await app.waitFor("label:/^Call: Receiver/");
  await declare({ ...TUNER, args_schema: { ...args_schema, night: undefined, hour: { type: "int" } } });
  await until(app, () => app.shows("Nothing of this name is asked for"));
  expect(app.shows("This has to be given")).toBe(true);
  await studio.write("ui/Tuner/component.json", "{");
  await until(app, () => app.shows("label:/problem/"));
  expect(await studio.read(FILE)).toBe(before);
});

test("a screen is found by its name and written ready to be filled in", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await atTheCall(app);
  await app.press("text:/^At two she goes to sleep/");
  // End is the end of the row in a window, and the words take two.
  await app.keyboard.press("Down");
  await app.keyboard.press("End");
  await app.keyboard.press("Enter");
  await app.type("label:Scene", "/tun");
  await app.waitFor("label:What to write");
  await app.waitFor("The green receiver. What it stays on is what is heard.");
  await picture(app, "component-insert");
  await app.keyboard.press("Enter");
  await until(app, async () => (await saved()).includes("@call ui:Tuner(night=1)\n"));
});

const HEARTBEAT = (kind: string) => `heartbeat:
  description: The picture beats once.
  params: { strength: 0.2, sound:, tail: 0.4 }
  fields:
    strength: { label: How hard, control: ${kind}, min: 0, max: 1, step: 0.05 }
    sound: { label: What is heard, control: audio, kind: se }
    tail: { label: Fades over, advanced: true }
  do:
    - "@camera zoom={strength}"
    - "@se {sound}"
`;

test("a directive of the game's own has the same controls, and its line stays as short", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await studio.write("directives.yaml", HEARTBEAT("slider"));
  const file = "scenes/ch01_post_office.scene.md";
  const text = await studio.read(file);
  const [head, ...rest] = text.split("\n## ");
  await studio.write(file, [`${head}\n## heart\n\nOne.\n\n@heartbeat sound=door\n`, ...rest].join("\n## "));
  await app.waitFor("label:/^Heartbeat/");
  await app.press("label:/^Heartbeat/");
  await app.waitFor("label:How hard");
  expect(app.shows("label:Fades over")).toBe(false);
  await picture(app, "shorthand-card");
  // Held and let go where it was, it stays left out.
  await app.drag("label:How hard", { x: 0 });
  expect(await saved(file)).toContain("\n@heartbeat sound=door\n");
  await app.drag("label:How hard", { x: 60 });
  const strength = /\n@heartbeat sound=door strength=(0\.\d+)\n/.exec(await saved(file))![1]!;
  expect(Number(strength)).toBeGreaterThan(0.2);
  await studio.write("directives.yaml", HEARTBEAT("number"));
  await until(app, () => app.value("label:How hard") === strength && app.shows("label:What is heard"));
});

test("the HUD reads a variable or a calculation, and changes neither", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await app.waitFor("label:Scene");
  await app.press("Look");
  await app.press("HUD");
  const items = async () => (JSON.parse(await studio.read("theme.json")) as { hud?: { items?: { label: string; expr: string }[] } }).hud?.items ?? [];
  const before = (await items()).length;
  await app.press("Add a value");
  await app.wait(300);
  const index = before + 1;
  await app.press(`label:Value ${index}`);
  await app.press("role:option >> trust.sena");
  await until(app, async () => (await items())[before]?.expr === "trust.sena");
  await choose(`How Value ${index} is given`, "Worked out from others");
  await app.clear(`label:Value ${index}`);
  await app.type(`label:Value ${index}`, "trust.sena + pages");
  await app.submit(`label:Value ${index}`);
  await until(app, async () => (await items())[before]?.expr === "trust.sena + pages");
  await picture(app, "hud-reading");
});

test("what the HUD reads goes on with the story and back with it", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await app.waitFor("label:Scene");
  const theme = JSON.parse(await studio.read("theme.json")) as object;
  await studio.write("theme.json", JSON.stringify({ ...theme, hud: { enabled: true, items: [{ label: "Sena", expr: "trust.sena" }] } }));
  await atTheCall(app);
  const now = () => Number(/Sena: (\d+)/.exec(said(app))?.[1]);
  await until(app, () => said(app).includes("Continue") && !Number.isNaN(now()));
  const before = now();
  const files = await contents(studio.folder);
  await app.press("label:Simulate The orchestra");
  await app.waitUntil(() => now() === before + 1);
  await app.press("label:Back one line");
  await app.waitUntil(() => said(app).includes("Continue") && now() === before);
  expect(await contents(studio.folder)).toEqual(files);
});

test("another night is there when the game is opened again", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await atTheCall(app);
  const before = await studio.read(FILE);
  await choose("Night", "4");
  await saved();
  await app.press("The Midnight Band >> nth=0");
  await app.press("Close the game");
  await app.press("label:/^Open ?The Midnight Band$/");
  await app.waitFor("label:Simulate result");
  expect(app.shows("label:Night")).toBe(true);
  expect(await studio.read(FILE)).toBe(before.replace(CALL, "@call ui:Tuner(night=4) -> heard"));
});

test("the card is worked with the keys alone", async () => {
  studio = await openBand({ reducedMotion: true }, { hinted: ["back"] });
  const { app } = studio;
  await atTheCall(app);
  const before = await studio.read(FILE);
  // Into its form, where the night is the first thing.
  await app.keyboard.press("mod+enter");
  await app.wait(300);
  await app.keyboard.press("Enter");
  await app.waitFor("role:option >> The third");
  await picture(app, "component-keys");
  await app.keyboard.press("Escape");
  expect(await saved()).toBe(before);
  await app.keyboard.press("Enter");
  await app.keyboard.press("ArrowDown");
  await app.keyboard.press("Enter");
  expect(await saved()).toBe(before.replace(CALL, "@call ui:Tuner(night=4) -> heard"));
});

test("the card in a small window, in the dark and in other languages", async () => {
  for (const language of ["zh-CN", "ja"] as const) {
    const simulate = TABLES[language]["Simulate result"]!;
    studio = await openBand({ reducedMotion: true, width: 1024, height: 640, colorScheme: "dark" }, { hinted: ["back"], language });
    const { app } = studio;
    await asComponent();
    await studio.write(FILE, (await studio.read(FILE)).replace(/## start[^\n]*\n/, (head) => `${head}\n${CALL}\n`));
    await app.press("text:/The Third Night|第三夜/ >> nth=0");
    await app.press("label:/Tuner/ >> nth=0");
    await app.waitFor(`label:${simulate}`);
    await picture(app, `component-${language}`);
    if (language === "zh-CN") {
      await studio.end();
    }
  }
});
