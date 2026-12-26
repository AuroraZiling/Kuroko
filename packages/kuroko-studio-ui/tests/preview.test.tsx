import { mkdir, readFile, writeFile } from "fs/promises";
import { afterEach, expect, test } from "nsh/test";
import { inflateSync } from "zlib";

import { CLIP, contents, openBand, openBible, type Opened, openStudio, pause, picture, until, windowed } from "./game";

// Looking at something and hearing it writes nothing, and leaves everything where it was. Pictures, videos and sound are
// those of a window: without one there are none.


let studio: Opened;
afterEach(() => studio.end());

/** The color of a point of the window. */
async function colorAt(x: number, y: number): Promise<{ red: number; green: number; blue: number }> {
  const png = Buffer.from(await studio.app.screenshot());
  const [wide, scale] = [png.readInt32BE(16), png.readInt32BE(16) / studio.app.layout("id:viewer")!.width];
  // The viewer is not as wide as the window: the ratio of the pixels is a multiple of a quarter.
  const ratio = Math.floor(scale * 4) / 4;
  const [column, row] = [Math.round(x * ratio), Math.round(y * ratio)];
  const each = png[25] === 6 ? 4 : 3;
  const parts: Buffer[] = [];
  for (let at = 8; at < png.length; at += 12 + png.readInt32BE(at)) {
    if (png.toString("latin1", at + 4, at + 8) === "IDAT") parts.push(png.subarray(at + 8, at + 8 + png.readInt32BE(at)));
  }
  const packed = inflateSync(Buffer.concat(parts));
  // A line is told by the one above it and by what is left of each byte: nothing else of the picture is unpacked.
  const until = (column + 1) * each;
  let above = new Uint8Array(until);
  for (let line = 0; line <= row; line += 1) {
    const from = line * (wide * each + 1);
    const now = new Uint8Array(until);
    for (let at = 0; at < until; at += 1) {
      const [left, up, corner] = [now[at - each] ?? 0, above[at]!, above[at - each] ?? 0];
      const near = left + up - corner;
      const [a, b, c] = [Math.abs(near - left), Math.abs(near - up), Math.abs(near - corner)];
      const guess = [0, left, up, (left + up) >> 1, a <= b && a <= c ? left : b <= c ? up : corner][packed[from]!]!;
      now[at] = packed[from + 1 + at]! + guess;
    }
    above = now;
  }
  const [red, green, blue] = above.subarray(until - each);
  return { red: red!, green: green!, blue: blue! };
}

const reduced = { reducedMotion: true };
const VIEWER = "id:viewer";

/** Everything that the writer would find changed. */
const kept = async () => ({ files: await contents(studio.folder), state: studio.app.shows("Saved") });

test("a picture is looked at large, gone up to, gone through and left as it was", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  if (!(await windowed(app, "the large preview of pictures"))) return;
  await openBible(app, "Pictures");
  const before = await kept();
  await app.type("label:Find a file", "studio");
  await app.waitUntil(() => !app.shows("label:archive"));
  await app.press("label:studio clear");
  await app.keyboard.press("space");
  await app.waitFor(VIEWER);
  await app.waitFor("id:viewer >> text:/^Backgrounds, 1920 × 1080, PNG$/");
  expect(app.shows("id:viewer >> text:1 of 4")).toBe(true);
  expect(app.shows("id:viewer >> text:The stage shows all of it.")).toBe(true);
  await picture(app, "preview-picture");
  // Nearer by a button and by the wheel, and back to all of it.
  const whole = app.texts("id:nearness")[0];
  await app.press("id:viewer >> 100%");
  await app.waitUntil(() => app.texts("id:nearness")[0] === "100%");
  await app.press("id:viewer >> All of it");
  await app.waitUntil(() => app.texts("id:nearness")[0] === whole);
  // The arrows go through what is listed, and end where that ends.
  for (const name of ["studio dark", "studio dawn", "studio rain", "studio rain"]) {
    await app.keyboard.press("right");
    await app.waitFor(`id:viewer >> text:${name}`);
  }
  expect(app.shows("id:viewer >> text:4 of 4")).toBe(true);
  // One is kept beside the next.
  await app.press("id:viewer >> Compare");
  await app.press("label:The one before");
  await app.waitFor("id:viewer >> text:studio dawn");
  expect(app.count("id:pictured")).toBe(2);
  await picture(app, "preview-compare");
  await app.press("id:viewer >> On the stage");
  await app.waitFor("id:viewer >> text:A copy of the stage. Nothing is written.");
  await app.wait(400);
  await picture(app, "preview-staged");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows(VIEWER));
  // Where the writer was: what is looked for, what is chosen, and the keyboard.
  expect(app.value("label:Find a file")).toBe("studio");
  expect(app.shows("id:closely >> text:studio clear")).toBe(true);
  await app.keyboard.press("space");
  await app.waitFor(VIEWER);
  await app.keyboard.press("space");
  await app.waitUntil(() => !app.shows(VIEWER));
  expect(await kept()).toEqual(before);
});

test("a video shows its first picture, and a later one where it is gone to", async () => {
  studio = await openStudio(reduced);
  const { app } = studio;
  if (!(await windowed(app, "the pictures of a video"))) return;
  await mkdir(`${studio.folder}/assets/video`, { recursive: true });
  await writeFile(`${studio.folder}/assets/video/change.mp4`, await readFile(CLIP));
  await writeFile(`${studio.folder}/assets/video/broken.mp4`, "no video at all");
  await openBible(app, "Pictures");
  await app.waitFor("label:change");
  const before = await kept();
  await app.press("label:change");
  await app.keyboard.press("space");
  await app.waitFor("id:film");
  await app.waitUntil(() => /^0:0[23]\.\d$/.test(app.texts("id:whole")[0] ?? ""));
  await app.wait(500);
  await picture(app, "preview-video-first");
  const film = app.layout("id:film")!;
  const seen = () => colorAt(film.x + 160, film.y + 40);
  const first = await seen();
  expect(first.red > 180 && first.blue < 100).toBe(true);
  // It waits for whoever plays it.
  expect(app.texts("id:passed")[0]).toBe("0:00.0");
  await app.drag("id:viewer >> label:Where it is", { x: 1000, y: 0 });
  await app.wait(900);
  await picture(app, "preview-video-later");
  const later = await seen();
  expect(later.blue > 180 && later.red < 100).toBe(true);
  expect(Number(app.texts("id:passed")[0]!.slice(2))).toBeGreaterThan(2);
  await app.press("id:viewer >> label:Stop, back to the start");
  await app.waitUntil(() => app.texts("id:passed")[0] === "0:00.0");
  await app.press("id:viewer >> label:Play");
  await app.waitUntil(() => app.texts("id:passed")[0] !== "0:00.0");
  // It is over soon, and can be played again.
  await app.waitFor("id:viewer >> label:Play");
  // The one beside it is no video: it says so, and nothing of this one is left.
  await app.press("label:The one before");
  await app.waitFor("id:viewer >> text:/^The file cannot be shown: /", { timeout: 15000 });
  expect(app.shows("id:film")).toBe(false);
  await picture(app, "preview-video-broken");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows(VIEWER));
  expect(await kept()).toEqual(before);
});

test("a figure is looked at whole, with other expressions, and on the stage", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  if (!(await windowed(app, "the large preview of somebody"))) return;
  await app.press("Cast");
  await app.waitFor("label:Sena: tired");
  const before = await kept();
  await app.press("label:Sena: tired");
  await app.press("label:Preview");
  await app.waitFor("id:viewer >> text:Sena tired");
  await app.wait(300);
  await picture(app, "preview-figure");
  await app.press("id:viewer >> label:smile");
  await app.waitFor("id:viewer >> text:Sena smile");
  await app.press("id:viewer >> On the stage");
  await app.wait(400);
  await picture(app, "preview-figure-staged");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows(VIEWER));
  expect(await kept()).toEqual(before);
});

test("a card of the script is looked at by the keyboard, which is back in the script after it", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  if (!(await windowed(app, "the keyboard in the large preview"))) return;
  const before = await kept();
  await app.press("label:Background: studio clear >> nth=0");
  await app.waitFor("label:Preview studio clear");
  await picture(app, "preview-card");
  await app.keyboard.press("alt+enter");
  await app.waitFor(VIEWER);
  await app.keyboard.press("right");
  await app.waitFor("id:viewer >> text:Instead of “studio clear”. Reset: Description");
  await picture(app, "preview-card-other");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows(VIEWER));
  await app.keyboard.press("alt+enter");
  await app.waitFor(VIEWER);
  await app.waitFor("id:viewer >> text:It is at this line already");
  await app.keyboard.press("space");
  await app.waitUntil(() => !app.shows(VIEWER));
  expect(await kept()).toEqual(before);
});

test("what is no picture is shown on a copy of the stage", async () => {
  studio = await openStudio(reduced);
  const { app } = studio;
  if (!(await windowed(app, "transitions, weather and movements in the large preview"))) return;
  await openBible(app, "Pictures");
  await app.press("label:New movement");
  await app.type("label:Title", "Small nod");
  await app.press("Create");
  await app.waitFor("id:timeline");
  await until(app, async () => (await studio.read("animations/small_nod.yaml").catch(() => "")) !== "");
  await app.press("Bible");
  await app.waitFor("label:small nod");
  const before = await kept();
  await app.rightClick("label:small nod");
  await app.press("text:Preview");
  await app.waitFor(VIEWER);
  await app.waitFor("id:viewer >> label:What it moves here");
  await app.waitFor("id:viewer >> label:Play");
  await picture(app, "preview-movement");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows(VIEWER));
  // What is still to be made says what it is to be.
  await app.press("label:post office, still to be made");
  await app.keyboard.press("space");
  await app.waitFor("id:viewer >> text:It has no file yet. The game shows this in its place.");
  await picture(app, "preview-missing");
  await app.keyboard.press("space");
  await app.waitUntil(() => !app.shows(VIEWER));
  expect(await kept()).toEqual(before);
});

test("a sound is steered, and can be ended whatever the list shows", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await openBible(app, "Sound");
  await app.waitFor("label:Listen to night");
  const before = await kept();
  await app.press("label:Listen to night");
  await app.waitUntil(() => app.shows("id:heard") || app.shows("It cannot be heard"));
  if (app.shows("It cannot be heard")) return console.log("not tested without a sound device: the steering of a sound");
  await app.type("label:Find a file", "iwao_008");
  await app.waitUntil(() => !app.shows("label:Stop night"));
  // Its row is gone, and the way to silence is not.
  await app.waitFor("id:heard >> text:night");
  // A sound takes its own time, whatever clock the window has.
  await until(app, () => app.texts("id:heard >> id:passed")[0] !== "0:00");
  await picture(app, "preview-heard");
  await app.press("id:heard >> label:Pause");
  await pause(app, 200);
  const waits = app.texts("id:heard >> id:passed")[0];
  await pause(app, 1300);
  expect(app.texts("id:heard >> id:passed")[0]).toBe(waits);
  await app.drag("id:heard >> label:Where in night it is", { x: 20, y: 0 });
  await app.wait(300);
  const middle = app.texts("id:heard >> id:passed")[0]!;
  expect(middle).not.toBe(waits);
  await app.press("id:heard >> label:Go on");
  await until(app, () => app.texts("id:heard >> id:passed")[0] !== middle);
  await app.press("id:heard >> label:Mute it");
  await app.press("id:heard >> label:Stop");
  await app.waitUntil(() => !app.shows("id:heard"));
  expect(await kept()).toEqual(before);
  // In a window each press takes some seconds while a sound is heard.
}, 90_000);

test("the last sound that was asked for is the one that is heard", async () => {
  studio = await openBand(reduced);
  const { app } = studio;
  await openBible(app, "Sound");
  await app.type("label:Find a file", "iwao_008");
  await app.waitFor("label:Listen to iwao 008");
  const before = await kept();
  await app.press("label:Listen to iwao 008");
  await app.waitUntil(() => app.shows("id:heard") || app.shows("It cannot be heard"));
  if (app.shows("It cannot be heard")) return console.log("not tested without a sound device: one sound after another");
  // One after the other, faster than any of them ends: the last one is heard, and nothing an earlier one says ends it.
  await app.clear("label:Find a file");
  await app.type("label:Find a file", "iwao_00");
  await app.press("label:Listen to iwao 009");
  await app.press("label:Listen to iwao 008");
  await app.waitFor("id:heard >> text:iwao 008");
  expect(app.shows("id:heard >> text:/“/")).toBe(true);
  await app.press("id:heard >> label:The next one");
  await app.waitFor("id:heard >> text:iwao 009");
  // The page it was heard on is left: it goes silent with it.
  await app.press("Pictures");
  await app.waitUntil(() => !app.shows("id:heard"));
  expect(await kept()).toEqual(before);
});

test("music goes from the end of its loop to where that begins", async () => {
  studio = await openStudio(reduced);
  const { app } = studio;
  await openBible(app, "Sound");
  await app.press("label:Listen to evening");
  await app.waitUntil(() => app.shows("id:heard") || app.shows("It cannot be heard"));
  if (app.shows("It cannot be heard")) return console.log("not tested without a sound device: the loop of a piece");
  await app.waitFor("label:Repeats from 0:28.5 to 0:51.4");
  await app.press("Hear the seam");
  const seconds = () => {
    const [minutes, rest] = (app.texts("id:heard >> id:passed")[0] ?? "0:0").split(":");
    return Number(minutes) * 60 + Number(rest);
  };
  await until(app, () => seconds() >= 48);
  await until(app, () => seconds() < 40);
  expect(seconds()).toBeGreaterThanOrEqual(28);
  await app.press("id:heard >> label:Stop");
  await app.waitUntil(() => !app.shows("id:heard"));
});
