// The languages of a game, for the list and the page.

import type { GameLanguage } from "../native/types";
import type { Studio } from "../studio";
import { t } from "../words";

/** The languages of the game, that of the scripts first. */
export const languagesOf = (studio: Studio) => studio.ask<GameLanguage[]>((project) => project.languages());

export const languageOf = (studio: Studio, tag: string): GameLanguage | null => languagesOf(studio).find((language) => language.tag === tag) ?? null;

/** What of a language is gone through now, one after the other: its texts or its recordings. */
export function reviewed(studio: Studio): "texts" | "voices" | null {
  const { part, tag } = studio.tongue();
  if (studio.view() !== "bible" || studio.section() !== "languages" || part === "numbers") return null;
  const language = languageOf(studio, tag);
  return language === null || language.damaged ? null : part;
}

/** How far something is: `40 of 378`. */
export const share = (done: number, all: number) => t("%{done} of %{all}", { done: whole(done), all: whole(all) });

/** A number as people write it. */
export const whole = (number: number) => String(Math.round(number)).replace(/\B(?=(\d{3})+$)/g, " ");

/** How much is done of a language's texts. */
export const done = ({ progress }: GameLanguage) => progress.texts - progress.missing - progress.outdated;

/** Has players choose a language, or no longer. */
export function offer(studio: Studio, tag: string, on: boolean): boolean {
  const all = languagesOf(studio).filter((language) => language.offered && language.tag !== tag);
  const tags = all.map((language) => language.tag);
  return studio.setManifest(["locales", "supported"], on ? [...tags, tag] : tags);
}
