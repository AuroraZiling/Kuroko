// The keys of the story: one table of what they do. The player's own choices
// are in their settings, and only those that differ from the table.

import { keymap } from "nsh";

import type { Preferences } from "./runtime/game-ui";

/** What a key can do. */
export type KeyAction =
  | "advance"
  | "back"
  | "previousChoice"
  | "nextChoice"
  | "skip"
  | "auto"
  | "hide"
  | "save"
  | "load"
  | "quickSave"
  | "quickLoad"
  | "backlog"
  | "glossary"
  | "map"
  | "settings"
  | "voicing"
  | "describe";

export interface KeyEntry {
  action: KeyAction;
  /** The player's own key for it, as `nsh/keymap` writes it. */
  key: string;
  /** It goes on while the key is held. */
  repeat?: true;
  /** It works on a screen of the game's own too, where letters may be typed. */
  anywhere?: true;
  /** It works on the title screen and in the menu as well. */
  always?: true;
}

/** In the order the settings show them. */
export const KEYS: readonly KeyEntry[] = [
  { action: "advance", key: "space" },
  { action: "back", key: "pageup", repeat: true },
  { action: "previousChoice", key: "shift+pageup" },
  { action: "nextChoice", key: "shift+pagedown" },
  { action: "skip", key: "f" },
  { action: "auto", key: "a" },
  { action: "hide", key: "h" },
  { action: "save", key: "s" },
  { action: "load", key: "l" },
  { action: "quickSave", key: "f5", anywhere: true },
  { action: "quickLoad", key: "f9", anywhere: true },
  { action: "backlog", key: "b" },
  { action: "glossary", key: "g" },
  { action: "map", key: "m" },
  { action: "settings", key: "c" },
  { action: "voicing", key: "v", always: true },
  { action: "describe", key: "d" },
];

/** The keys a game has a use for. `speaks` is whether the device can read aloud. */
export const keysOf = ({ glossary, flowchart }: { glossary: boolean; flowchart: boolean }, speaks: boolean): readonly KeyEntry[] => {
  const has: Partial<Record<KeyAction, boolean>> = { glossary, map: flowchart, voicing: speaks, describe: speaks };
  return KEYS.filter(({ action }) => has[action] ?? true);
};

/** What always does the same, so that nobody can lock themselves out: reading on, the menu, choosing, moving about. */
const FIXED = ["enter", "escape", "tab", "shift+tab", "up", "down", "left", "right", ..."123456789"];

/** The key of an action; empty for none. */
export const keyOf = (preferences: Preferences, { action, key }: KeyEntry): string => preferences.keys[action] ?? key;

/** The key as this system's keyboards call it. */
export const keyName = (key: string): string => same(key) ?? key;

/** A name both ways of writing a key have in common; `null` for what is no key. */
function same(key: string): string | null {
  try {
    return keymap.label(key);
  } catch {
    return null;
  }
}

/** Whether a key can be given to an action: it is one, the system leaves it to apps, and it has no fixed use. */
export function isFree(key: string): boolean {
  const label = same(key);
  if (label === null || FIXED.some((fixed) => same(fixed) === label)) return false;
  try {
    keymap.bind(key, () => {}, { scope: "app" })();
    return true;
  } catch {
    return false;
  }
}

/** Which other of `entries` have the key of `entry` too. */
export function shares(preferences: Preferences, entry: KeyEntry, entries = KEYS): KeyAction[] {
  const own = keyOf(preferences, entry);
  if (own === "") return [];
  const label = same(own);
  return entries.filter((other) => other !== entry && keyOf(preferences, other) !== "" && same(keyOf(preferences, other)) === label).map(({ action }) => action);
}

/** The settings' `keys` once `entry` has `key`. What is as the player has it by itself is not kept. */
export function withKey(preferences: Preferences, entry: KeyEntry, key: string): Preferences["keys"] {
  const { [entry.action]: _, ...others } = preferences.keys;
  return same(key) === same(entry.key) && key !== "" ? others : { ...others, [entry.action]: key };
}
