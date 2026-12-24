import { setColorScheme, signal, Storage } from "nsh";

import type { Section } from "./studio";
import { type Language, speakStudio } from "./words";

/** A game that was open before. */
export interface Recent {
  folder: string;
  title: string;
  /** When it was open last, in milliseconds. */
  opened?: number;
}

/** The panes whose size the writer sets: widths, and the height of the problems. */
export type Pane = "list" | "page" | "stage" | "problems" | "motion";

/** What Studio remembers on this computer; a game's own files hold none of it. */
export interface Settings {
  recents: Recent[];
  /** The look, or the system's. */
  scheme: "light" | "dark" | "system";
  /** The language Studio speaks; `null` for the computer's. */
  language: Language | null;
  /** Whether the list of a section is open, where the writer chose. */
  lists: { [section in Section]?: boolean };
  /** The stage stands beside the page. */
  stage: boolean;
  /** The problems are open below. */
  problems: boolean;
  /** In points, where the writer changed them. */
  sizes: { [pane in Pane]?: number };
  /** The rehearsal is heard. */
  sound: boolean;
  safeArea: boolean;
  /** Where each game was exported to last, by its folder and the target. */
  exports: { [game: string]: { [target: string]: string } };
}

const KEY = "studio";
const RECENTS = 8;
const NONE: Settings = {
  recents: [],
  scheme: "system",
  language: null,
  lists: {},
  stage: true,
  problems: false,
  sizes: {},
  sound: false,
  safeArea: false,
  exports: {},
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
  remember({ recents: state().recents.filter((recent) => recent.folder !== folder) });
}
