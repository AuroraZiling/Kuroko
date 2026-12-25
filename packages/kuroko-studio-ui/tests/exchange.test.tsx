import { readdir, unlink, writeFile } from "fs/promises";
import { expect, test } from "nsh/test";

import { openBand, openBible, type Opened } from "./game";

// What is done with a language is done with the one that is on the screen, however the writer came to it.

const CHINESE = { tag: "zh-CN", name: "简体中文" };
const JAPANESE = { tag: "ja", name: "日本語" };
type Language = typeof CHINESE;

const MORE = "label:What to do with these texts";
const SHARED = "night1_001";
const texts = async ({ read }: Opened, { tag }: Language) => JSON.parse(await read(`locales/${tag}.json`)) as { beats: Record<string, { text: string }> };
const offered = async ({ read }: Opened) => (JSON.parse(await read("kuroko.json")) as { locales: { supported: string[] } }).locales.supported;

/** What is another in a file than it was, by where it is in it. */
function changes(was: unknown, now: unknown, at: string[] = []): Record<string, [unknown, unknown]> {
  if (was === null || now === null || typeof was !== "object" || typeof now !== "object") return was === now ? {} : { [at.join(".")]: [was, now] };
  const [a, b] = [was, now] as Record<string, unknown>[];
  return Object.assign({}, ...[...new Set([...Object.keys(a!), ...Object.keys(b!)])].map((key) => changes(a![key], b![key], [...at, key])));
}

/** Goes across to a language by its name in the bar, and not by way of all of them. */
async function turnTo({ app }: Opened, from: Language, to: Language): Promise<void> {
  await app.press(`label:Language: ${from.name}`);
  await app.press(`label:/^${to.name}/`);
  await app.waitFor(`label:Texts in ${to.name}`);
}

test("a language that was turned to is the one that is written, taken in and offered", async () => {
  /** What the system's dialogs were asked, and what they answer. */
  const asked: string[] = [];
  let answer: string | null = null;
  const studio = await openBand(
    {
      reducedMotion: true,
      modules: {
        "kuroko/studio": {
          "StudioDialogs.save": (_title: string, name: string) => (asked.push(name), answer),
          "StudioDialogs.open": () => answer,
        },
      },
    },
    { sizes: { review: 800 } },
  );
  const { app, folder, read, end } = studio;
  const place = folder.replace(/\/game$/, "");
  try {
    // Every id has words of its own in each language.
    const band = await texts(studio, CHINESE);
    const beats = Object.fromEntries(Object.entries(band.beats).map(([key, beat]) => [key, beat.text ? { ...beat, text: `日 ${beat.text}` } : beat]));
    await studio.write("locales/ja.json", JSON.stringify({ ...band, language: "ja", beats }, null, 2) + "\n");
    await studio.write("kuroko.json", (await read("kuroko.json")).replace('["en", "zh-CN"]', '["en", "zh-CN", "ja"]'));
    await openBible(app, "Languages");
    await app.waitFor("label:/^日本語, Texts/");
    await app.press("label:/^日本語, Texts/");
    await app.waitFor("label:Texts in 日本語");
    // What is looked for stays from one to the next.
    await app.type("label:Find a text", SHARED);
    await app.waitFor("1 in the list");

    for (const [from, to] of [[JAPANESE, CHINESE], [CHINESE, JAPANESE]] as const) {
      await turnTo(studio, from, to);
      expect(app.value("label:Find a text")).toBe(SHARED);
      for (const [format, menu] of [["csv", "Write a table for a spreadsheet…"], ["po", "Write a PO file for translators…"]] as const) {
        const before = { [from.tag]: await read(`locales/${from.tag}.json`), [to.tag]: await texts(studio, to) };
        const said = (before[to.tag] as Awaited<ReturnType<typeof texts>>).beats[SHARED]!.text;

        // Nothing is written by who thinks better of it.
        [answer, asked.length] = [null, 0];
        await app.press(MORE);
        await app.press(menu);
        await app.wait(100);
        expect(asked).toEqual([`${to.tag}.${format}`]);
        expect((await readdir(place)).filter((name) => name.endsWith(format))).toEqual([]);

        const file = `${place}/${to.tag}.${format}`;
        answer = file;
        await app.press(MORE);
        await app.press(menu);
        await app.waitFor("The texts are written");
        const table = await read(`../${to.tag}.${format}`);
        expect(table).toContain(said);
        expect(table).not.toContain(((await texts(studio, from)).beats[SHARED] ?? { text: "-" }).text);

        // One row comes back changed.
        const mine = `${format}: ${to.name}`;
        await writeFile(file, table.replace(said, mine));
        await app.press(MORE);
        await app.press("Take in what came back…");
        await app.waitFor(`text:/${mine}/`);
        const now = await texts(studio, to);
        expect(changes(before[to.tag] as typeof now, now)).toEqual({ [`beats.${SHARED}.text`]: [said, mine] });
        expect(await read(`locales/${from.tag}.json`)).toBe(before[from.tag]);
        expect(await offered(studio)).toEqual(["en", "zh-CN", "ja"]);
        await unlink(file);
      }
      // Whom players can choose is only in the manifest.
      const [was, manifest] = [await Promise.all([from, to].map(({ tag }) => read(`locales/${tag}.json`))), await read("kuroko.json")];
      await app.press(MORE);
      await app.press(`text:Players can choose ${to.name}`);
      await app.wait(200);
      expect(await offered(studio)).toEqual(["en", "zh-CN", "ja"].filter((tag) => tag !== to.tag));
      await app.press(MORE);
      await app.press(`text:Players can choose ${to.name}`);
      await app.wait(200);
      expect((await offered(studio)).toSorted()).toEqual(["en", "ja", "zh-CN"]);
      await studio.write("kuroko.json", manifest);
      await app.wait(50);
      expect(await Promise.all([from, to].map(({ tag }) => read(`locales/${tag}.json`)))).toEqual(was);
    }
  } finally {
    await end();
  }
});

test("what a dialog was asked for stays what it is about, whatever is opened meanwhile", async () => {
  let answer: (path: string | null) => void = () => {};
  const later = () => new Promise<string | null>((resolve) => (answer = resolve));
  const studio = await openBand(
    { reducedMotion: true, modules: { "kuroko/studio": { "StudioDialogs.save": later, "StudioDialogs.asset": later } } },
    { sizes: { review: 800 } },
  );
  const { app, folder, read, write, end } = studio;
  const place = folder.replace(/\/game$/, "");
  try {
    const band = await texts(studio, CHINESE);
    await write("locales/ja.json", JSON.stringify({ ...band, language: "ja", beats: { [SHARED]: { ...band.beats[SHARED], text: "日本語の一行目" } } }, null, 2) + "\n");
    await openBible(app, "Languages");
    await app.waitFor("label:/^日本語, Texts/");
    await app.press("label:/^日本語, Texts/");
    await app.waitFor("label:Texts in 日本語");
    await app.press(MORE);
    await app.press("Write a table for a spreadsheet…");
    await turnTo(studio, JAPANESE, CHINESE);
    answer(`${place}/texts.csv`);
    await app.waitFor("The texts are written");
    expect(await read("../texts.csv")).toContain("日本語の一行目");

    // A recording is that of the line it was chosen for.
    await app.press("Voices");
    await app.waitFor("label:Lines to record in 简体中文");
    await app.press("text:iwao_002");
    await app.waitFor("label:The line");
    const id = () => app.texts().map((text) => /^(\S+) · scenes\//.exec(text)?.[1]).find(Boolean)!;
    const first = id();
    await app.press("Choose its recording…");
    await app.keyboard.press("mod+enter");
    await app.waitUntil(() => id() !== first);
    const second = id();
    answer(`${folder}/assets/audio/voice/iwao_005.ogg`);
    await app.waitFor("One recording is in the game");
    const taken = await readdir(`${folder}/assets/audio/voice/zh-CN`);
    expect(taken.map((name) => `zh-CN/${name.replace(/\.\w+$/, "")}`)).toEqual([first]);
    expect(first).not.toBe(second);
  } finally {
    await end();
  }
});
