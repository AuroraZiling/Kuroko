// The receiver of the example as a player has it, with one more station that is nothing but files.

import { readdir, readFile } from "fs/promises";
import { type App, expect, open, test } from "nsh/test";

import { BAND } from "./game";

const PILOT = "id: pilot\norder: 4\nname: The pilot boat\nat: 620\nwidth: 60\nnight_1: A pilot, asking for a light\n";
const CALL = "@call ui:Tuner(night=1) -> heard";

/** The files of the example whose text a game is made of. */
async function band(): Promise<Record<string, string>> {
  const files: Record<string, string> = {};
  for (const folder of ["", "scenes/", "characters/", "data/stations/", "locales/", "ui/"]) {
    for (const name of await readdir(`${BAND}/${folder}`)) {
      if (/\.(md|yaml|json)$/.test(name) && name !== "CREDITS.md") files[folder + name] = (await readFile(`${BAND}/${folder}${name}`, "utf8")).replaceAll("\r\n", "\n");
    }
  }
  return files;
}

/** The example, with a pilot at 620 who is answered, and the receiver at the very beginning. */
async function withPilot(): Promise<Record<string, string>> {
  const files = await band();
  const scene = files["scenes/night1.scene.md"]!;
  const at = scene.indexOf(CALL);
  const block = scene.slice(at, scene.indexOf("@endif", at) + "@endif".length);
  const answered = block.replace("@else", '@elif heard == "pilot"\n@jump #pilot\n@else');
  files["scenes/night1.scene.md"] = `${scene.replace(block, "Later.").replace(/## start[^\n]*\n/, (head) => `${head}\n${answered}\n\n`).trimEnd()}\n\n## pilot\n\nThe pilot thanks you for the light.\n\n@jump #end\n`;
  files["data/stations/pilot.yaml"] = PILOT;
  files["ui/extensions.json"] = files["ui/extensions.json"]!.replace('"static"]', '"static", "pilot"]');
  const chinese = JSON.parse(files["locales/zh-CN.json"]!);
  chinese.records["stations/pilot/night_1"] = { source: "A pilot, asking for a light", text: "领航员在要一盏灯" };
  files["locales/zh-CN.json"] = JSON.stringify(chinese);
  return files;
}

/** Turns the dial with the keys, five for a press, to a place on it. */
async function turnTo(app: App, from: number, to: number): Promise<void> {
  const key = to < from ? "ArrowLeft" : "ArrowRight";
  for (let presses = Math.abs(to - from) / 5; presses > 0; presses -= 1) await app.keyboard.press(key);
}

async function atTheDial(language: string): Promise<App> {
  const start = language === "en" ? "New game" : "开始游戏";
  const app = await open("../../kuroko-player-ui/tests/game.tsx", {
    clock: {},
    platform: "windows",
    width: 1280,
    height: 720,
    locale: language,
    host: { params: { files: await withPilot() } },
  });
  await app.waitFor(start);
  await app.press(start);
  await app.clock!.runFor(2000);
  await app.waitFor(language === "en" ? "The green receiver" : "绿色接收机");
  return app;
}

test("the dial finds a station that is one more file, and the story answers it", async () => {
  const app = await atTheDial("en");
  await app.waitFor("Noise");
  await turnTo(app, 1010, 620);
  await app.waitFor("A pilot, asking for a light");
  await app.press("Stay here");
  await app.clock!.runFor(3000);
  await app.waitFor("label:The pilot thanks you for the light.");
});

test("between the stations there is noise, and the story goes where it always did", async () => {
  const app = await atTheDial("en");
  await turnTo(app, 1010, 700);
  await app.waitFor("Noise");
  await app.press("Stay here");
  await app.clock!.runFor(3000);
  await app.waitFor("label:/^Noise\\. You turn the dial/");
});

test("the station speaks the language of the player", async () => {
  const app = await atTheDial("zh-CN");
  await turnTo(app, 1010, 620);
  await app.waitFor("领航员在要一盏灯");
  await turnTo(app, 620, 830);
  await app.waitFor("一支舞曲乐队，非常遥远");
});
