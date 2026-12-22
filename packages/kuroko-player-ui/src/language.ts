// The interface speaks the language the story is told in.

import { localeSettings } from "nsh";
import { setLocale } from "nsh/i18n";

import words from "../locales/en.json";

/**
 * The interface's words in English, for `addTranslations`: an app ships only the translations of its own folder, so one
 * that shows parts of this interface adds them itself.
 */
export const WORDS: Readonly<Record<string, string>> = words;

/** The device's languages before any game was opened, best first. */
export const DEVICE_LANGUAGES: readonly string[] = localeSettings().languages;

/** Shows the interface in `language`, as the player's own country writes it. */
export function speak(language: string): void {
  const own = DEVICE_LANGUAGES.find((tag) => tag === language || tag.startsWith(`${language}-`));
  try {
    setLocale(own ?? language);
  } catch {
    // A game may name its language in a way that is no tag.
    setLocale(null);
  }
}
