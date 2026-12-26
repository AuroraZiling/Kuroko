// What Studio remembers of a game on this computer: where the writer was in each part of it. It is read once, when the game
// is opened, and nothing of it is believed: whoever asks for it looks whether it is still there.

import type { Json } from "./native/types";
import { remember, settings } from "./settings";

/** How long the writer rests before it is written. */
const REST_MS = 500;
/** How many games are remembered. */
const GAMES = 24;

export class Memory {
  readonly #folder: string;
  readonly #kept: { [name: string]: Json };
  readonly #parts = new Map<string, () => Json>();
  #rest: number | undefined;

  constructor(folder: string) {
    this.#folder = folder;
    this.#kept = { ...settings().places[folder] };
  }

  /** What was remembered as `name`; `null` for nothing. */
  recall<T>(name: string): Partial<T> | null {
    const kept = this.#kept[name];
    return kept === undefined || kept === null ? null : (kept as Partial<T>);
  }

  /** Remembers from now on what `read` says as `name`. Returns what ends that. */
  attend(name: string, read: () => Json): () => void {
    this.#parts.set(name, read);
    return () => {
      if (this.#parts.get(name) !== read) return;
      this.#kept[name] = read();
      this.#parts.delete(name);
    };
  }

  /** Something of it is another now: it is written once that rests. */
  touch(): void {
    clearTimeout(this.#rest);
    this.#rest = setTimeout(() => this.write(), REST_MS);
  }

  write(): void {
    clearTimeout(this.#rest);
    for (const [name, read] of this.#parts) this.#kept[name] = read();
    const { [this.#folder]: before, ...others } = settings().places;
    if (JSON.stringify(before ?? {}) === JSON.stringify(this.#kept)) return;
    const games = Object.entries(others).slice(1 - GAMES);
    remember({ places: { ...Object.fromEntries(games), [this.#folder]: { ...this.#kept } } });
  }
}
