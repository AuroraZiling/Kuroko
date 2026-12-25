// What is shown at once and written when no further step comes, as what the arrow keys move.

/** Those that have something to write. */
const waiting = new Set<Later>();

/**
 * Something that is put off until it rests for a moment. Whatever else is done with the files comes after it: they are never
 * read, changed or saved without it (`writeWaiting`). So `write` has to hold on to what it is about, and not to look for
 * it once it is called.
 */
export class Later {
  readonly #ms: number;
  #write: (() => void) | null = null;
  #rest: number | undefined;

  constructor(ms: number) {
    this.#ms = ms;
  }

  /** Calls `write` after a rest, in place of what was put off before. */
  put(write: () => void): void {
    this.drop();
    this.#write = write;
    this.#rest = setTimeout(() => this.now(), this.#ms);
    waiting.add(this);
  }

  /** Does what was put off, without waiting any longer. */
  now(): void {
    const write = this.#write;
    this.drop();
    write?.();
  }

  /** Forgets what was put off. */
  drop(): void {
    clearTimeout(this.#rest);
    this.#write = null;
    waiting.delete(this);
  }
}

/** Does everything that was put off. */
export function writeWaiting(): void {
  for (const later of [...waiting]) later.now();
}
