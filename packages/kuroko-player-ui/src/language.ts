// The interface speaks the language the story is told in.

import { type Accessor, localeSettings, signal } from "nsh";
import { addTranslations, setLocale } from "nsh/i18n";

import { type MenuWords, servedBy, TRANSLATIONS, wordsIn } from "./words";

/** The device's languages before any game was opened, best first. */
export const DEVICE_LANGUAGES: readonly string[] = localeSettings().languages;

const turned = signal(false);
const spoken = signal(DEVICE_LANGUAGES[0] ?? "en");

/** The language the interface speaks. */
export const interfaceLanguage: Accessor<string> = spoken;

/** Whether the interface is laid out from the right. */
export const rightToLeft: Accessor<boolean> = turned;

/**
 * Shows the interface in `language`, as the player's own country writes it. `menu` are the words a game has for it, by
 * key; those of the game before are gone.
 */
export function speak(language: string, menu: MenuWords = {}): void {
  const own = DEVICE_LANGUAGES.find((tag) => tag === language || tag.startsWith(`${language}-`));
  const tag = own ?? language;
  try {
    // Under this very tag: what a tag lacks is looked for in English, not in the same language of another country.
    addTranslations({ [tag]: wordsIn(tag, menu) });
    setLocale(tag);
    turned.set(fromRight(tag));
    spoken.set(servedBy(tag) === null && Object.keys(menu).length === 0 ? "en" : tag);
  } catch {
    // A game may name its language in a way that is no tag.
    setLocale(null);
    turned.set(fromRight(DEVICE_LANGUAGES[0] ?? "en"));
    spoken.set(DEVICE_LANGUAGES[0] ?? "en");
  }
}

/** Has the interface speak to the device's owner until a game is open: `pt-PT` and `zh-HK` have no words of their own. */
export function greet(): void {
  const served = DEVICE_LANGUAGES.filter((tag) => servedBy(tag) !== null && TRANSLATIONS[tag] === undefined);
  for (const tag of served) addTranslations({ [tag]: wordsIn(tag) });
}

/** The languages that are written from the right. */
const FROM_RIGHT = new Set(["ar", "arc", "ckb", "dv", "fa", "he", "iw", "ks", "ps", "sd", "syr", "ug", "ur", "yi"]);

/** Whether `language` is written from the right, so that what comes next is at the left. */
function fromRight(language: string): boolean {
  const [first, ...rest] = language.toLowerCase().split("-");
  if (rest.includes("latn") || rest.includes("cyrl")) return false;
  return FROM_RIGHT.has(first!) || rest.includes("arab") || rest.includes("hebr");
}
