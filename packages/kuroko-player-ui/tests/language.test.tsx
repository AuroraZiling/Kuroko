import { type App, expect, open, test } from "nsh/test";

const SCENE = `---
title: Dusk
---
## start
<!-- @id a -->
**Rin**: Good evening, {{name}}. The lamps are lit, and the last train has not left yet.

<!-- @id b -->
@choice
- Sit down -> @jump #sit
- Go home [disabled_if: true, hint: "Too early"] -> @jump #sit

## sit
<!-- @id c -->
@call ui:Sign() -> name

@mode nvl
<!-- @id d -->
The kettle sings.

<!-- @id e -->
**Rin**: Tea?

@ending done "Tea at Last"
`;

/** A real window goes through the whole story frame by frame. */
const SLOW_MS = 120_000;

const option = (source: string, text: string) => ({ source, text });
const JAPANESE = {
  schema_version: 1,
  language: "ja",
  names: { Rin: "凛" },
  titles: { "Test Game": "試しの遊び", Dusk: "夕暮れ", "Tea at Last": "やっとお茶" },
  hud: { Love: "好感度" },
  hints: { "Too early": "まだ早い" },
  records: { "seals/fox/name": { source: "The fox", text: "狐" }, "seals/owl/name": { source: "The owl", text: "" } },
  beats: {
    a: { source: "Good evening, {{name}}. The lamps are lit, and the last train has not left yet.", text: "こんばんは、{{name}}。灯りはともり、終電はまだ出ていません。" },
    b: { options: [option("Sit down", "座る"), option("Go home", "帰る")] },
    d: { source: "The kettle sings.", text: "やかんが鳴る。" },
    e: { source: "Tea?", text: "お茶は？" },
  },
};

const SEALS = {
  "data/seals/fox.yaml": "id: fox\norder: 1\nname: The fox\nmark: fox\n",
  "data/seals/owl.yaml": "id: owl\norder: 2\nname: The owl\nmark: owl\n",
};

/** Opens a game in English and Japanese on a device in `locale`, on a clock the test moves. */
async function play(locale: string, more: { storage?: Record<string, string>; width?: number; height?: number } = {}): Promise<App> {
  const manifest = { locales: { default: "en", supported: ["en", "ja"] } };
  return open("./game.tsx", {
    clock: {},
    platform: "windows",
    locale,
    localeSettings: { languages: [locale] },
    width: 1280,
    height: 720,
    ...more,
    host: { params: { scene: SCENE, manifest, more: SEALS, assets: ["assets/ui/owl.png"], locales: { ja: JAPANESE } } },
  });
}

const EVENING = "label:/^Good evening, Yuma/";
const KONBANWA = "label:/^こんばんは、Yuma/";

/** Saves a picture on a real platform; a headless run draws nothing. */
async function picture(app: App, name: string): Promise<void> {
  await app.clock!.runFor(600);
  await app.screenshot(`.nsh/shots/${name}.png`).catch(() => {});
}

/** A click on the stage. */
async function click(app: App): Promise<void> {
  await app.press("id:player", { position: { x: 640, y: 200 } });
  await app.clock!.runFor(50);
}

async function choose(app: App, language: string, second: string): Promise<void> {
  await app.press(`label:/(Read in|表示言語): ${language}$/`);
  await app.clock!.runFor(300);
  await app.press(`label:/(Also show|併記する言語): ${second}$/`);
  await app.clock!.runFor(300);
}

test("a player is met in the language of their device", async () => {
  const app = await play("ja-JP");
  await app.waitFor("試しの遊び");
  await app.press("はじめから");
  await app.waitFor(KONBANWA);
  await app.waitFor("凛");
  await app.waitFor("label:好感度: 0");
  await app.waitFor("バックログ");
  expect(app.shows(EVENING)).toBe(false);
  await click(app);
  await click(app);
  await app.waitFor("座る");
  await app.waitFor("まだ早い");
});

test("a language that the game does not have leaves its own", async () => {
  const app = await play("fr-FR");
  await app.waitFor("Test Game");
  await app.press("New game");
  await app.waitFor(EVENING);
});

test("the language changes in the middle of a line, and a second one joins it", async () => {
  const app = await play("en-US");
  await app.waitFor("New game");
  await app.press("New game");
  await app.waitFor(EVENING);
  await app.press("Config");
  await app.waitFor("Read in");
  await choose(app, "日本語", "English");
  await picture(app, "two-languages-settings");
  // The pages speak the language as well.
  await app.waitFor("設定");
  await app.press("label:物語に戻る");
  await app.waitFor(KONBANWA);
  await app.waitFor(EVENING);
  await picture(app, "two-languages-line");
  // The line was shown whole: the next press leaves it.
  await click(app);
  await app.waitFor("座る");
  await app.waitFor("Sit down");
  await picture(app, "two-languages-choice");
  await app.press("label:座る");
  await app.clock!.runFor(1000);
  // A screen of the game's own keeps what the player does in it.
  await app.waitFor("Sign here");
  // What it shows of the game's is in the language of the story, as far as that is translated.
  await app.waitFor("text:fox: 狐 (no picture)");
  await app.waitFor("text:owl: The owl");
  await app.press("label:Sign as Mio");
  await app.clock!.runFor(3000);
  await click(app);
  await app.waitFor("label:お茶は？");
  await app.waitFor("label:Tea?");
  // The page keeps both of its earlier line too.
  await app.waitFor("label:やかんが鳴る。");
  await app.waitFor("label:The kettle sings.");
  await picture(app, "two-languages-page");

  await app.press("バックログ");
  await app.waitFor("label:ここまで戻る：やかんが鳴る。");
  await picture(app, "two-languages-backlog");
  await app.waitFor("The kettle sings.");
  await app.press("role:tab[設定]");
  await choose(app, "English", "None");
  await app.press("label:Back to the story");
  await app.waitFor("label:Tea?");
  expect(app.shows("label:お茶は？")).toBe(false);
}, SLOW_MS);

test("the choice and the saves are kept, and read in the language of the day", async () => {
  const app = await play("en-US");
  await app.waitFor("New game");
  await app.press("New game");
  await app.waitFor(EVENING);
  await app.press("Q.Save");
  await app.waitFor("Saved");
  await app.press("Config");
  await choose(app, "日本語", "なし");
  await app.press("label:物語に戻る");
  await app.press("ロード");
  await app.waitFor("夕暮れ");
  await app.clock!.runFor(3000);

  // Another run, on a device that is still in English.
  const later = await play("en-US", { storage: app.storage() });
  await later.waitFor("試しの遊び");
  await later.press("つづきから");
  await later.waitFor(KONBANWA);
}, SLOW_MS);

test("the menus speak the device's language where they can, in any of its countries", async () => {
  for (const [locale, start] of [["pt-PT", "Novo jogo"], ["zh-HK", "開始遊戲"], ["zh-SG", "开始游戏"], ["ko-KR", "새 게임"], ["it-IT", "New game"]] as const) {
    const manifest = { locales: { default: locale, supported: [locale] } };
    const app = await open("./game.tsx", { clock: {}, locale, localeSettings: { languages: [locale] }, width: 1280, height: 720, host: { params: { scene: SCENE, manifest } } });
    await app.waitFor(start);
  }
});

const HEBREW = {
  schema_version: 1,
  language: "he",
  menu: {
    "title.start": { source: "New game", text: "משחק חדש" },
    "page.settings": { source: "Settings", text: "הגדרות" },
    "quick.settings": "הגדרות",
    "menu.back": { source: "Back to the story", text: "" },
  },
  beats: {
    a: { source: "Good evening, {{name}}. The lamps are lit, and the last train has not left yet.", text: "ערב טוב, {{name}}. {wave}המנורות{/wave} דולקות, והרכבת האחרונה טרם יצאה." },
  },
};

test("a game has words of its own for the menus, which turn around with their language", async () => {
  const manifest = { locales: { default: "en", supported: ["en", "he"] } };
  const app = await open("./game.tsx", {
    clock: {},
    platform: "windows",
    locale: "he",
    localeSettings: { languages: ["he"] },
    width: 1280,
    height: 720,
    host: { params: { scene: SCENE, manifest, locales: { he: HEBREW }, parts: false } },
  });
  await app.waitFor("משחק חדש");
  // What it leaves out is in English.
  await app.waitFor("Load");
  await app.press("משחק חדש");
  await app.waitFor("Rin");
  await app.clock!.runFor(3000);
  // The name is at the right, over the start of the line.
  expect(app.layout("Rin")!.x > 640).toBe(true);
  // The picture is no text: its left stays at the left.
  expect(app.layout("id:stage-views")!.x).toBe(0);
  await app.press("הגדרות");
  await app.waitFor("label:Back to the story");
  await choose(app, "English", "None");
  await app.waitFor("Reading");
  await app.press("label:Back to the story");
  await app.waitFor(EVENING);
  await app.clock!.runFor(3000);
  expect(app.layout("Rin")!.x < 640).toBe(true);
  // The words of the other language are gone with it.
  await app.waitFor("Config");
});
