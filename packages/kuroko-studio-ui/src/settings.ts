import { setColorScheme, signal, Storage } from "nsh";
import type { DockAreaLayout } from "nsh/base";

/** A game that was open before. */
export interface Recent {
  folder: string;
  title: string;
}

/** What Studio remembers on this computer; a game's own files hold none of it. */
export interface Settings {
  recents: Recent[];
  /** The look, or the system's. */
  scheme: "light" | "dark" | "system";
  /** The arranged panels of each workspace. */
  layouts: { [workspace: string]: DockAreaLayout };
  /** The rehearsal is heard. */
  sound: boolean;
  safeArea: boolean;
  /** Where each game was exported to last, by its folder and the target. */
  exports: { [game: string]: { [target: string]: string } };
}

const KEY = "studio";
const RECENTS = 8;
const NONE: Settings = { recents: [], scheme: "system", layouts: {}, sound: false, safeArea: false, exports: {} };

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
}

export function remember(change: Partial<Settings>): void {
  state.update((settings) => ({ ...settings, ...change }));
  if (change.scheme !== undefined) setColorScheme(change.scheme);
  Storage.setItem(KEY, JSON.stringify(state())).catch((error: unknown) =>
    console.warn("Studio's settings were not kept:", error),
  );
}

/** Puts a game first in the list of the ones that were open. */
export function rememberGame(recent: Recent): void {
  const others = state().recents.filter(({ folder }) => folder !== recent.folder);
  remember({ recents: [recent, ...others].slice(0, RECENTS) });
}

export function forgetGame(folder: string): void {
  remember({ recents: state().recents.filter((recent) => recent.folder !== folder) });
}
