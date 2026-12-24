import { type App, expect, test } from "nsh/test";

import { play } from "./play";

const STORY = `@bg street "A street at dusk"
@show rin/normal

**Rin**: The first line.

**Rin**: The second line.

Nobody says this.
@choice
- Sit down -> @jump #sit
- Not now [disabled_if: true, hint: "Too early"] -> @jump #sit
- Go home -> @jump #sit

## sit
@call ui:Sign() -> name

**Rin**: Hello, {{name}}.

@ending done "Tea at Last"
`;

const all = (app: App) => (app.texts("id:said")[0] ?? "").split("\n");
/** What was said since the last time, without who said it. */
function listener(app: App): () => string[] {
  let count = all(app).filter(Boolean).length;
  return () => {
    const said = all(app).filter(Boolean);
    const since = said.slice(count).map((text) => text.replace(/^[^|]*\| /, ""));
    count = said.length;
    return since;
  };
}
const equal = (a: unknown, b: unknown) => expect(JSON.stringify(a)).toBe(JSON.stringify(b));

test("a story is finished by ear", async () => {
  const app = await play(STORY, { params: { speaks: true } });
  const since = listener(app);
  const wait = (ms: number) => app.clock!.runFor(ms);
  equal(since(), []);
  await app.keyboard.press("v");
  await wait(2000);
  equal(since(), ["Reading aloud", "Test Game"]);
  await app.keyboard.press("Tab");
  await wait(1000);
  equal(since(), ["New game"]);
  await app.keyboard.press("Enter");
  await wait(3000);
  // Whoever goes on speaking is not named again.
  equal(since(), ["Rin: The first line."]);
  await app.keyboard.press("space");
  await wait(3000);
  equal(since(), ["The second line."]);
  await app.keyboard.press("d");
  await wait(3000);
  equal(since(), ["The picture: A street at dusk. Here: Rin: A work apron. Love: 0"]);
  await app.keyboard.press("space");
  await wait(3000);
  equal(since(), ["Nobody says this."]);
  await app.keyboard.press("space");
  await wait(3000);
  equal(since(), ["1 of 3: Sit down", "2 of 3: Not now, not available, Too early", "3 of 3: Go home"]);
  await app.keyboard.press("down");
  await wait(20);
  // The next one cuts the one before.
  await app.keyboard.press("down");
  await wait(1000);
  equal(since(), ["Sit down…", "Go home"]);
  await app.keyboard.press("Enter");
  await app.waitFor("Sign here");
  await wait(1000);
  since();
  await app.press("label:Sign with the controller");
  await app.waitFor("label:Hello, Pad.");
  await wait(3000);
  expect(since().at(-1)).toBe("Rin: Hello, Pad.");
  await app.keyboard.press("space");
  await wait(3000);
  equal(since(), ["Ending", "Tea at Last"]);
});

test("the menu is read, and what is turned there", async () => {
  const app = await play(STORY, { params: { speaks: true } });
  await app.keyboard.press("v");
  await app.press("Settings");
  await app.clock!.runFor(3000);
  const since = listener(app);
  const press = async (button: string) => {
    await app.host.send("pad", { type: "down", button, repeat: false, family: "xbox" });
    await app.clock!.runFor(3000);
  };
  for (const button of ["right", "right", "down", "down", "down", "down", "south", "right_shoulder"]) await press(button);
  equal(since(), [
    "Text size. 100%",
    // Its value alone is read as it changes.
    "105%",
    "Dialogue box. 100%",
    "Text speed. 40/s",
    "Pause in auto mode. 1.2 s",
    "Skip unread text. off. Skipping does not stop at lines you have not read.",
    "on",
    "Gallery",
  ]);
});

test("the player takes one of the voices that know the language, and how fast it is", async () => {
  const app = await play(STORY, { params: { speaks: true } });
  await app.keyboard.press("v");
  await app.press("Settings");
  await app.waitFor("label:Voice: Ben");
  expect(app.shows("label:Voice: Rei")).toBe(false);
  await app.press("label:Voice: Ben");
  await app.press("label:Close");
  await app.press("New game");
  await app.clock!.runFor(3000);
  expect(all(app).at(-1)).toBe("en ben| Rin: The first line.");
  // It begins with where the player is, and the story in its own language.
  await app.keyboard.press("v");
  await app.waitUntil(() => all(app).at(-1)!.endsWith("| No longer reading aloud"));
  await app.keyboard.press("v");
  await app.clock!.runFor(3000);
  expect(all(app).at(-1)).toBe("en ben| Rin: The first line.");
  await app.keyboard.press("v");
  await app.waitUntil(() => all(app).at(-1)!.endsWith("| No longer reading aloud"));
  await app.keyboard.press("space");
  await app.clock!.runFor(3000);
  expect(all(app).at(-1)!.endsWith("| No longer reading aloud")).toBe(true);
});

test("the story waits until a line was read, and the time for a choice until the options were", async () => {
  // A line takes 10 ms for each letter: this one four seconds.
  const long = "word ".repeat(80).trim();
  const app = await play(`${long}\n\nThe next.\n\n@choice timeout=2s default=1\n- ${"One ".repeat(60).trim()} -> @jump #a\n- Two -> @jump #b\n\n## a\nIt was one.\n\n## b\nIt was two.\n`, {
    params: { speaks: true },
    storage: { "com.example.test:profile": JSON.stringify({ preferences: { text_speed: 0, auto_delay_ms: 100 } }) },
  });
  await app.keyboard.press("v");
  await app.press("New game");
  await app.keyboard.press("a");
  await app.clock!.runFor(3000);
  expect(app.shows("label:The next.")).toBe(false);
  await app.waitFor("label:Two");
  // Over two seconds of reading, and then the two that the script gives.
  await app.clock!.runFor(3500);
  expect(app.shows("label:Two")).toBe(true);
  await app.clock!.runFor(1500);
  expect(all(app).some((text) => text.endsWith("| It was one."))).toBe(true);
});

test("a voice that was recorded is not talked over, and neither is a screen reader", async () => {
  const assets = ["assets/audio/voice/rin_001.ogg"];
  const scene = `**Rin** (voice=rin_001): With a voice.\n\n**Rin**: Without one.\n`;
  const app = await play(scene, { params: { speaks: true, assets } });
  await app.keyboard.press("v");
  await app.clock!.runFor(3000);
  const since = listener(app);
  await app.press("New game");
  await app.waitFor("label:With a voice.");
  await app.clock!.runFor(3000);
  equal(since(), []);
  await app.keyboard.press("space");
  await app.clock!.runFor(3000);
  equal(since(), ["Without one."]);

  const read = await play(scene, { params: { speaks: true }, modules: { nsh: { screenReaderEnabled: () => true } } });
  await read.keyboard.press("v");
  await read.press("New game");
  await read.clock!.runFor(3000);
  equal(all(read), [""]);
});
