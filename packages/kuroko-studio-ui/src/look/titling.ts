// What the title screen would be with another picture or other music. It is looked at and heard before a file is copied.

import { batch, type Signal, signal } from "nsh";

import { split } from "../files";
import type { Studio } from "../studio";

/** What the files of the title screen are called, whatever their kind. */
export const TITLE = "title";

export type TitleKind = "bg" | "bgm";

/** Something that is tried. */
export interface Trial {
  /** The file it would be a copy of. */
  from: string;
  /** What that is called. */
  name: string;
  /** What the title screen had when this was begun; `null` for nothing. It is replaced only while it is still that. */
  was: string | null;
}

export class Titling {
  readonly #studio: Studio;
  readonly picture: Signal<Trial | null> = signal<Trial | null>(null);
  readonly music: Signal<Trial | null> = signal<Trial | null>(null);
  /** Whether the picture that is there is shown, to compare the other one with. */
  readonly before: Signal<boolean> = signal(false);

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  #of(kind: TitleKind): Signal<Trial | null> {
    return kind === "bg" ? this.picture : this.music;
  }

  /** Shows the title screen with another file. */
  try(kind: TitleKind, from: string): void {
    batch(() => {
      this.#of(kind).set({ from, name: split(from).name, was: this.#studio.thereOf(kind, TITLE)?.version ?? null });
      if (kind === "bg") this.before.set(false);
    });
  }

  /** Copies what is tried into the game. It stays a trial where that was called off or went wrong. */
  async apply(kind: TitleKind): Promise<void> {
    const trial = this.#of(kind)();
    if (trial === null) return;
    const placed = await this.#studio.replaceSeen(kind, TITLE, trial.from, trial.was);
    if (placed.length > 0 && this.#of(kind)() === trial) this.cancel(kind);
  }

  /** By what name a file is heard: one of the game is the same one in every list. */
  heardAs(from: string): string {
    const folder = `${this.#studio.snapshot().folder}/`;
    return from.startsWith(folder) ? from.slice(folder.length) : from;
  }

  /** Shows the title screen as it is again. */
  cancel(kind?: TitleKind): void {
    const music = kind === "bg" ? null : this.music();
    const { listener } = this.#studio;
    if (music !== null && listener.heard() === this.heardAs(music.from)) listener.stop();
    batch(() => {
      if (kind !== "bgm") {
        this.picture.set(null);
        this.before.set(false);
      }
      if (kind !== "bg") this.music.set(null);
    });
  }
}
