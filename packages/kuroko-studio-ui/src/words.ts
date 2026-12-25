// Studio's own words. The player's in it, and those of a game that is played, are `kuroko-player-ui`'s.

import { signal, untracked } from "nsh";
import { DEVICE_LANGUAGES, speak } from "kuroko-player-ui";

import ja from "../words/ja.json";
import zhCN from "../words/zh-CN.json";

/** A language Studio speaks. */
export type Language = "en" | "zh-CN" | "ja";

type Table = Readonly<Record<string, string>>;

/** By the English words, which are what the code has: what a table lacks shows in English. */
export const TABLES: Readonly<Record<Exclude<Language, "en">, Table>> = { "zh-CN": zhCN, ja };

/** The languages, each by its own name. */
export const LANGUAGES: readonly { value: Language; title: string }[] = [
  { value: "en", title: "English" },
  { value: "zh-CN", title: "简体中文" },
  { value: "ja", title: "日本語" },
];

/** The first of the device's languages that Studio speaks. */
export function deviceLanguage(tags: readonly string[] = DEVICE_LANGUAGES): Language {
  for (const tag of tags) {
    const [first] = tag.toLowerCase().split("-");
    if (first === "ja" || first === "en") return first;
    // The traditional script is not the simplified one, but nearer than English.
    if (first === "zh") return "zh-CN";
  }
  return "en";
}

const spoken = signal<Language>(deviceLanguage());

/** The language Studio speaks. What reads it, as `t` does, follows it. */
export const language = () => spoken();

/** Has Studio speak `wanted`, or the device's language, and the player's parts in it as well. */
export function speakStudio(wanted: Language | null): void {
  spoken.set(wanted ?? deviceLanguage());
  speak(untracked(spoken));
}

type Values = Readonly<Record<string, string | number>>;

const ENDS_IN_HAN = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}ー]$/u;
const STARTS_WITH_HAN = /^[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}ー]/u;

/** `text` with the values in it. A Latin name or a number stands apart from the Chinese or Japanese around it. */
function fill(text: string, values: Values): string {
  return text.split(/%\{(\w+)\}/).reduce((before, part, index) => {
    const next = index % 2 === 0 ? part : part in values ? String(values[part]) : `%{${part}}`;
    const apart =
      (ENDS_IN_HAN.test(before) && /^[A-Za-z\d]/.test(next)) || (/[A-Za-z\d]$/.test(before) && STARTS_WITH_HAN.test(next));
    return apart ? `${before} ${next}` : before + next;
  });
}

/** What English says of a text of the code's: words that mean two things say after `||` which of them it is. */
const english = (text: string): string => text.split("||", 1)[0]!;

/**
 * English words of Studio's in the language it speaks, with `values` for what they have in `%{…}`. A whole sentence is
 * one text: its parts stand in another order elsewhere. Call it where the words are shown, so that they follow the language.
 * Where one English word is two elsewhere, as "Lines" are, the text says which it is: `t("Lines||somebody says")`.
 */
export function t(text: string, values: Values = {}): string {
  const now = spoken();
  return fill((now === "en" ? undefined : TABLES[now][text]) ?? english(text), values);
}

/** Marks English words in a table of the code's, for what shows them with `t`. */
export const w = <Text extends string>(text: Text): Text => text;

/** The rows of a table with their words in the language Studio speaks. */
export function told<Row extends { title?: string; label?: string; hint?: string; about?: string }>(rows: readonly Row[]): Row[] {
  return rows.map((row) => {
    const now = { ...row };
    for (const key of ["title", "label", "hint", "about"] as const) if (row[key]) now[key] = t(row[key]);
    return now;
  });
}

/** The same for a number of things: `one` for one of them, `many` for others. Both may say `%{count}`. */
export function tn(count: number, one: string, many: string, values: Values = {}): string {
  const all = { count, ...values };
  // Chinese and Japanese have one form; the tables have that of many.
  return spoken() === "en" && count === 1 ? fill(english(one), all) : t(many, all);
}
