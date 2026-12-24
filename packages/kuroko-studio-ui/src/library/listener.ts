import { type Signal, signal } from "nsh";
import { StudioListener } from "kuroko/studio";

import { complain } from "../ui";
import { t } from "../words";

/** Plays the sounds of a game by themselves, one at a time. */
export class Listener {
  readonly #native: StudioListener;
  /** The file that is heard. */
  readonly heard: Signal<string | null> = signal<string | null>(null);

  constructor(folder: string) {
    this.#native = new StudioListener(folder);
  }

  /** Plays `file`, or stops it. */
  toggle(file: string): void {
    if (this.heard() === file) return this.stop();
    this.heard.set(file);
    this.#native
      .hear(file)
      // Another one that came in its place goes on.
      .then((ended) => ended && this.heard() === file && this.heard.set(null))
      .catch((error: unknown) => {
        if (this.heard() === file) this.heard.set(null);
        complain(t("It cannot be heard"), error);
      });
  }

  stop(): void {
    if (this.heard() === null) return;
    this.heard.set(null);
    this.#native.stop();
  }

  /** How long `file` is, in seconds; `null` when it does not say. */
  length(file: string): Promise<number | null> {
    return this.#native.length(file);
  }

  close(): void {
    this.stop();
    this.#native.dispose();
  }
}
