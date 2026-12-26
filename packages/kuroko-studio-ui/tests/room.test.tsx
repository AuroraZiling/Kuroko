import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture, said } from "./game";

// The page and what is beside it: the arrangements of Write, the margin, and a scene written from its line to its play.

const FILE = "scenes/ch01_post_office.scene.md";
const SHELVES = "Haru, sit down. We'll do the shelves.";
/** So far down that there is always as much above it. */
const FAR = "Something was behind it.";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** The whole script as it is on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  // It says so once the file is written, and not a moment earlier.
  await studio.app.waitFor("Saved");
  return studio.read(FILE);
}

async function keys(...presses: string[]) {
  for (const press of presses) {
    await studio.app.keyboard.press(press);
    await studio.app.wait(60);
  }
}

const arrange = async (way: string) => {
  await studio.app.press("label:Arrange the window");
  await studio.app.press(`label:/^${way}\\./`);
  await studio.app.wait(100);
};
/** In a narrow page the speaker is above the words, which are as much further down. */
const SPEAKER = 32;
const top = (selector: string) => studio.app.layout(selector)?.y ?? Number.NaN;

test("the page, the stage or the page alone has the room, and the caret stays where it is", async () => {
  const { app } = studio;
  await app.press(`text:${FAR}`);
  await app.keyboard.press("End");
  const wide = app.layout("id:stage")!.width;
  const at = top(`text:${FAR}`);
  await arrange("Rehearsal");
  expect(app.layout("id:stage")!.width > wide + 200).toBe(true);
  expect(Math.abs(top(`text:${FAR}`) - at) < SPEAKER).toBe(true);
  await arrange("Focus");
  await app.waitUntil(() => !app.shows("id:stage") && !app.shows("New scene"));
  expect(Math.abs(top(`text:${FAR}`) - at) < SPEAKER).toBe(true);
  // What was there before the page was alone is there again.
  await app.press("Show the panes");
  await app.waitFor("New scene");
  await app.waitFor("id:stage");
  expect(app.layout("id:stage")!.width > wide + 200).toBe(true);
  await arrange("Writing");
  expect(Math.abs(app.layout("id:stage")!.width - wide) < 2).toBe(true);
  expect(Math.abs(top(`text:${FAR}`) - at) < SPEAKER).toBe(true);
  // A window of another size keeps it too.
  app.setViewport(1024, 640);
  await app.wait(200);
  expect(top(`text:${FAR}`) > 88 && top(`text:${FAR}`) < 580).toBe(true);
  app.setViewport(1480, 920);
  await app.wait(200);
  expect(top(`text:${FAR}`) > 88 && top(`text:${FAR}`) < 860).toBe(true);
  await app.press("label:Back one line");
  await app.press("label:On to the next line");
  await app.press(`text:${FAR}`);
  await app.keyboard.press("End");
  // The keyboard does it as well, and the caret is where it was.
  await keys("mod+shift+f");
  await app.waitUntil(() => !app.shows("id:stage"));
  await keys("mod+shift+f");
  await app.waitFor("id:stage");
  await app.type("label:Scene", " Now.");
  expect(await saved()).toContain(`${FAR} Now.\n`);
});

test("the line at the caret stays in view while the window is pulled smaller and larger", async () => {
  const { app } = studio;
  await app.press(`text:${FAR}`);
  await app.keyboard.press("End");
  const at = top(`text:${FAR}`);
  const pull = async (from: number, to: number) => {
    for (let step = 0; step <= 12; step++) {
      const part = from + ((to - from) * step) / 12;
      app.setViewport(Math.round(1024 + 456 * part), Math.round(640 + 280 * part));
      await app.wait(16);
    }
    await app.wait(200);
  };
  await pull(1, 0);
  expect(top(`text:${FAR}`) > 88 && top(`text:${FAR}`) < 580).toBe(true);
  await pull(0, 1);
  expect(top(`text:${FAR}`) > 88 && top(`text:${FAR}`) < 860).toBe(true);
  // Whoever scrolls meanwhile is not brought back.
  await arrange("Rehearsal");
  await app.wheel("label:Scene", { y: -400 });
  await app.wait(1200);
  expect(Math.abs(top(`text:${FAR}`) - at) > 200).toBe(true);
});

test("the margin says which line is on the stage, whatever has the keyboard", async () => {
  const { app } = studio;
  await app.press("text:/I had you down/");
  const beside = () => Math.abs(top("id:playhead") - top("text:/I had you down/")) < 24;
  await app.waitUntil(beside);
  // In the form it stays.
  await app.type("label:Shown as", "");
  expect(beside()).toBe(true);
  // Without a stage no line is on it.
  await keys("mod+shift+b");
  await app.waitUntil(() => !app.shows("id:playhead"));
});

test("something is put between two blocks from the margin", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await app.hover(`text:${SHELVES}`);
  await app.press("label:Put something in here");
  await app.waitFor("label:What to put in");
  // What happens comes before who is there.
  expect(app.shows("Staging")).toBe(true);
  await keys("escape");
  await app.waitUntil(() => !app.shows("Staging"));
  expect(await saved()).toBe(before);
  await app.hover(`text:${SHELVES}`);
  await app.press("label:Put something in here");
  await app.type("label:A sound, a choice, somebody", "hill");
  await app.wait(100);
  await keys("Enter");
  await app.wait(200);
  const after = await saved();
  expect(after).toContain("@bg hill");
  // It is above the line or below it, and nothing else changed.
  expect(after.replace(/@bg hill\n\n?/, "").replaceAll(/\n+/g, "\n")).toBe(before.replaceAll(/\n+/g, "\n"));
});

test("a long exchange is written, staged, played and left at its line", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await app.press(`text:${SHELVES}`);
  await keys("End", "Enter");
  await app.type("label:Scene", "ハル、ここに座って。棚はわたしたちで片付けるから。");
  await keys("tab", "Enter");
  await app.type("label:Scene", "好吧。不过最后一封信要留给我，我想亲手把它放进邮袋里。");
  await keys("tab", "Enter");
  await app.type("label:Scene", "/hill");
  await app.waitFor("label:What to write");
  await keys("Enter");
  await app.type("label:Scene", "窗外的灯一盏一盏亮起来。");
  await app.waitUntil(() => said(app).includes("窗外的灯一盏一盏亮起来。"));
  await keys("Enter");
  await app.type("label:Scene", "/choice");
  await app.waitFor("label:What to write");
  await keys("Enter");
  await app.wait(100);
  await app.type("label:Scene", "把信交给她");
  await app.waitFor("Option: 把信交给她");
  await app.press("Add a condition >> nth=0");
  await app.wait(100);
  const written = await saved();
  expect(written).toContain("ハル、ここに座って。棚はわたしたちで片付けるから。\n");
  expect(written).toContain("好吧。不过最后一封信要留给我，我想亲手把它放进邮袋里。\n\n@bg hill\n\n窗外的灯一盏一盏亮起来。\n");
  expect(written).toMatch(/- 把信交给她 \[if: [^\]]+\]/);
  await picture(app, "exchange");
  // Without the stage the same form is beside the option, and there is one.
  await keys("mod+shift+b");
  await app.waitUntil(() => !app.shows("id:stage"));
  expect(app.count("label:Leads to")).toBe(0);
  await keys("mod+shift+b");
  await app.waitFor("id:stage");
  expect(app.count("label:Leads to")).toBe(1);
  // The other editor has the same line, and the same words.
  await app.press("text:窗外的灯一盏一盏亮起来。");
  await app.press("Source");
  await app.waitFor("label:Script");
  expect(app.value("label:Script")).toBe(written);
  await app.press("Visual");
  await app.waitFor("label:Scene");
  expect(await saved()).toBe(written);
  // All of it is taken back, and done again.
  await app.press("text:窗外的灯一盏一盏亮起来。");
  for (let step = 0; step < 40 && (await studio.read(FILE)) !== before; step++) {
    await app.keyboard.press("mod+z");
    await saved();
  }
  expect(await studio.read(FILE)).toBe(before);
  for (let step = 0; step < 40 && (await studio.read(FILE)) !== written; step++) {
    await app.keyboard.press("mod+shift+z");
    await saved();
  }
  expect(await studio.read(FILE)).toBe(written);
  // Played from its line, and left one further on.
  await app.press("text:/^好吧。不过/");
  await app.waitUntil(() => said(app).includes("好吧。不过"));
  await keys("shift+f5");
  await app.waitFor("id:player >> label:/^好吧。不过/");
  for (let press = 0; press < 6 && !app.shows("id:player >> label:/^窗外的灯/"); press++) await keys("space");
  await app.waitFor("id:player >> label:/^窗外的灯/");
  await keys("shift+f5");
  await app.waitUntil(() => !app.shows("id:player"));
  await app.waitUntil(() => said(app).includes("窗外的灯一盏一盏亮起来。"));
  await app.type("label:Scene", "");
  await keys("End");
  await app.type("label:Scene", "雨停了。");
  expect(await saved()).toContain("窗外的灯一盏一盏亮起来。雨停了。\n");
  // Some seventy presses: in a window each of them waits for the next picture of the screen.
}, 90_000);

test("the source opens at the line of the page", async () => {
  const { app } = studio;
  await app.press(`text:${SHELVES}`);
  await app.keyboard.press("End");
  await app.press("Source");
  await app.waitFor("label:Script");
  await app.wait(100);
  await app.type("label:Script", "");
  await keys("End");
  await app.type("label:Script", " Now.");
  expect(await saved()).toContain(`${SHELVES} Now.\n`);
  await app.press("Visual");
  await app.waitFor("label:Scene");
  await app.wait(100);
  await app.type("label:Scene", "");
  await keys("End");
  await app.type("label:Scene", " All of them.");
  expect(await saved()).toContain(`${SHELVES} Now. All of them.\n`);
});
