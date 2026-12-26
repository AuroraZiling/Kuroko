import { setColorScheme, signal, Storage } from "nsh";

import type { Habits } from "./library/shown";
import type { Json } from "./native/types";
import { type Language, speakStudio } from "./words";

/** A game that was open before. */
export interface Recent {
  folder: string;
  title: string;
  /** When it was open last, in milliseconds. */
  opened?: number;
}

/** The panes whose size the writer sets: widths, and the heights of what opens below. */
export type Pane = "drawer" | "parts" | "list" | "page" | "controls" | "stage" | "script" | "theater" | "queue" | "review" | "problems" | "motion";

/** What Studio remembers on this computer; a game's own files hold none of it. */
export interface Settings {
  recents: Recent[];
  /** The look, or the system's. */
  scheme: "light" | "dark" | "system";
  /** The language Studio speaks; `null` for the computer's. */
  language: Language | null;
  /** The drawer stands beside the script. */
  drawer: boolean;
  /** The stage stands beside the page. */
  stage: boolean;
  /** The stage stands over a translation, or a line to be recorded. It is not that of Write. */
  preview: boolean;
  /** Write is arranged for the rehearsal: the stage has more room than the page. */
  theater: boolean;
  /** Which parts of the forms are open, where the writer opened or closed them. */
  folds: { [part: string]: boolean };
  /** In points, where the writer changed them. */
  sizes: { [pane in Pane]?: number };
  /** The rehearsal is heard. */
  sound: boolean;
  /** How loud a sound is that is heard by itself, from 0 to 1. */
  loudness: number;
  safeArea: boolean;
  /** The hints that were given: each is there once. */
  hinted: readonly string[];
  /** How two versions of a text are shown. */
  comparing: "split" | "unified" | "list";
  /** The empty game that was made last, while its first steps are shown; whether it was played from them. */
  first: { folder: string; played: boolean } | null;
  /** Where each game was exported to last, by its folder and the target. */
  exports: { [game: string]: { [target: string]: string } };
  /** How the library of each game is listed, by the game's folder. */
  library: { readonly [game: string]: Partial<Habits> };
  /** Where the writer was in each game, by its folder: what `Memory` makes of it. */
  places: { readonly [game: string]: { readonly [part: string]: Json } };
}

const KEY = "studio";
const RECENTS = 8;
const NONE: Settings = {
  recents: [],
  scheme: "system",
  language: null,
  drawer: true,
  stage: true,
  preview: true,
  theater: false,
  folds: {},
  sizes: {},
  sound: false,
  loudness: 0.8,
  safeArea: false,
  hinted: [],
  comparing: "split",
  first: null,
  exports: {},
  library: {},
  places: {},
};

const state = signal<Settings>(NONE);

/** What Studio remembers. */
export const settings = () => state();

/** Reads what the last run remembered. */
export async function loadSettings(): Promise<void> {
  try {
    const kept = await Storage.getItem(KEY);
    if (kept !== null) state.set({ ...NONE, ...(JSON.parse(kept) as Partial<Settings>) });
  } catch (error) {
    console.warn("Studio's settings were not read:", error);
  }
  setColorScheme(state().scheme);
  speakStudio(state().language);
}

export function remember(change: Partial<Settings>): void {
  state.update((settings) => ({ ...settings, ...change }));
  if (change.scheme !== undefined) setColorScheme(change.scheme);
  if (change.language !== undefined) speakStudio(change.language);
  Storage.setItem(KEY, JSON.stringify(state())).catch((error: unknown) =>
    console.warn("Studio's settings were not kept:", error),
  );
}

/** Puts a game first in the list of the ones that were open. */
export function rememberGame(folder: string, title: string): void {
  const others = state().recents.filter((recent) => recent.folder !== folder);
  remember({ recents: [{ folder, title, opened: Date.now() }, ...others].slice(0, RECENTS) });
}

export function forgetGame(folder: string): void {
  const { recents, places } = state();
  const { [folder]: _, ...others } = places;
  remember({ recents: recents.filter((recent) => recent.folder !== folder), places: others });
}
