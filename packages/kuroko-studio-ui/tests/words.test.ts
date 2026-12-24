import { readdir, readFile, stat } from "fs/promises";
import { fileURLToPath } from "url";
import { expect, test } from "nsh/test";

import { directives } from "../src/script/directives";
import { LANGUAGES, speakStudio, t, TABLES } from "../src/words";
import { slashes } from "./game";

const PACKAGE = slashes(fileURLToPath(import.meta.url)).replace(/\/tests\/.*$/, "");

/** Studio's own code, by file. */
async function code(): Promise<Map<string, string>> {
  const found = new Map<string, string>([["App.tsx", await readFile(`${PACKAGE}/App.tsx`, "utf8")]]);
  const walk = async (folder: string): Promise<void> => {
    for (const name of await readdir(`${PACKAGE}/${folder}`)) {
      const file = `${folder}/${name}`;
      if ((await stat(`${PACKAGE}/${file}`)).isDirectory()) await walk(file);
      else if (/\.tsx?$/.test(name) && file !== "src/words.ts") found.set(file, await readFile(`${PACKAGE}/${file}`, "utf8"));
    }
  };
  await walk("src");
  return found;
}

const TEXT = String.raw`"((?:[^"\\]|\\.)*)"`;
const plain = (written: string) => JSON.parse(`"${written}"`) as string;

/** The texts a call of `name` gives after its first value, which has calls of its own in it. */
function after(text: string, name: string): string[][] {
  return [...text.matchAll(new RegExp(String.raw`(?<![\w.])${name}\(`, "g"))].map(({ index }) => {
    let at = index + name.length + 1;
    for (let depth = 0; depth > 0 || text[at] !== ","; at++) {
      if ("([{".includes(text[at]!)) depth++;
      else if (")]}".includes(text[at]!) && --depth < 0) return [];
    }
    const texts = new RegExp(String.raw`^(?:,\s*"(?:[^"\\]|\\.)*")+`).exec(text.slice(at))?.[0] ?? "";
    return [...texts.matchAll(new RegExp(TEXT, "g"))].map(([, words]) => plain(words!));
  });
}

/** The English words that are looked up, those of many things for a number of them. */
function lookedUp(text: string): string[] {
  return [
    ...[...text.matchAll(new RegExp(String.raw`(?<![\w.])[tw]\(\s*${TEXT}`, "g"))].map(([, words]) => plain(words!)),
    ...after(text, "tn").flatMap(([, many]) => many ?? []),
    ...after(text, "counted").flatMap(([one, many = `${one}s`]) => (one === undefined ? [] : [`%{count} ${many}`, `No ${many}`])),
  ];
}

const values = (text: string) => [...text.matchAll(/%\{\w+\}/g)].map(([value]) => value).sort();

test("every language has every word of Studio's", async () => {
  const wanted = new Set([...(await code()).values()].flatMap(lookedUp));
  // The engine says what each directive does.
  for (const { about } of directives) wanted.add(about);
  expect(wanted.size > 1000).toBe(true);
  for (const [language, table] of Object.entries(TABLES)) {
    expect({ language, missing: [...wanted].filter((words) => !table[words]) }).toEqual({ language, missing: [] });
    expect({ language, unused: Object.keys(table).filter((words) => !wanted.has(words)) }).toEqual({ language, unused: [] });
    const differ = Object.entries(table).filter(([words, said]) => values(words).join() !== values(said).join());
    expect({ language, differ }).toEqual({ language, differ: [] });
  }
  expect(LANGUAGES.map(({ value }) => value).filter((value) => value !== "en").sort()).toEqual(Object.keys(TABLES).sort());
});

/** What a person sees or hears of a view, and what a table of the code calls it. */
const SHOWN = "label|title|hint|placeholder|message|action|detail|says|about|undo|accessibilityLabel|accessibilityHint|searchPlaceholder";
/** Names of their own, which are the same everywhere. */
const NAMES = ["Kuroko Studio", "macOS", "English", "简体中文", "日本語", "affection.rin"];

test("no words are written past the tables", async () => {
  const past: string[] = [];
  for (const [file, text] of await code()) {
    // Only what is in double quotes is looked for in the tables.
    for (const [call] of text.matchAll(/(?<![\w.])(?:t|w|tn)\(\s*'.*/g)) past.push(`${file}: ${call}`);
    const bare = [
      ...text.matchAll(new RegExp(String.raw`(?<![\w.])(?:${SHOWN})=${TEXT}`, "g")),
      // In code a single small word is a name, as that of a label.
      ...text.matchAll(new RegExp(String.raw`(?<![\w.])(?:${SHOWN}): "([A-Z][^"]*|[^"]* [^"]*)"`, "g")),
      ...text.matchAll(new RegExp(String.raw`(?<![\w.])(?:${SHOWN})=\{\`((?:(?!t\()[^\`])*)\``, "g")),
      ...text.matchAll(/(?<=[a-z"}]>)\s*([A-Z][^<>{}=;()]*?)\s*(?=<\/)/g),
    ];
    for (const [, words = ""] of bare) {
      const said = words.replace(/\$\{[^}]*\}/g, "").trim();
      if (/[a-zA-Z]{2}/.test(said) && !NAMES.includes(said)) past.push(`${file}: ${words}`);
    }
  }
  expect(past).toEqual([]);
});

test("names in Latin letters stand apart from Chinese words", () => {
  speakStudio("zh-CN");
  expect(t("Open %{title}", { title: "Lantern Hill" })).toBe("打开 Lantern Hill");
  expect(t("Open %{title}", { title: "灯笼山" })).toBe("打开灯笼山");
  speakStudio("en");
  expect(t("Open %{title}", { title: "灯笼山" })).toBe("Open 灯笼山");
});
