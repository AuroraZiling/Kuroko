import { type Accessor, resource, type Signal, signal } from "nsh";
import type { Player } from "kuroko-player-ui";
import { StudioExample, StudioProject } from "kuroko/studio";

import type { GameCover } from "../native/types";
import { Play } from "../stage/play";
import { Studio } from "../studio";
import { wear } from "../theme";
import { complain } from "../ui";
import { t } from "../words";

/** What the finished story is called. */
export const EXAMPLE = "The Last Lamp on Lantern Hill";

interface Running {
  studio: Studio;
  play: Play;
}

/**
 * The example, before anybody makes a game of it: its cover, and a way to play it. It is in a folder of its own that is
 * gone with it; no game is made, and none is remembered.
 */
export class Example {
  readonly #unpacked: Promise<StudioExample> = StudioExample.unpack();
  readonly #running: Signal<Running | null> = signal(null);
  readonly #cover = resource(async () => {
    const example = await this.#unpacked.catch(() => null);
    return example && ((await StudioProject.cover(example.folder()).catch(() => null)) as unknown as GameCover | null);
  });
  #starting = false;
  #closed = false;

  /** Its cover, once it was read. */
  cover(): GameCover | null {
    return this.#cover() ?? null;
  }

  /** The player it is played in; `null` while it is not. */
  get player(): Accessor<Player | null> {
    return () => this.#running()?.play.player() ?? null;
  }

  async start(): Promise<void> {
    if (this.#starting || this.#running() !== null) return;
    this.#starting = true;
    let running: Running | null = null;
    try {
      const folder = (await this.#unpacked).folder();
      if (this.#closed) return;
      const studio = new Studio(StudioProject.open(folder));
      running = { studio, play: new Play(studio) };
      wear(studio.snapshot().look, true);
      await running.play.start();
    } catch (error) {
      complain(t("The game was not started"), error);
    } finally {
      this.#starting = false;
    }
    if (running === null) return;
    // It says itself why it did not start.
    if (this.#closed || running.play.player() === null) end(running);
    else this.#running.set(running);
  }

  stop(): void {
    const running = this.#running();
    if (running === null) return;
    this.#running.set(null);
    end(running);
  }

  close(): void {
    this.#closed = true;
    this.stop();
    void this.#unpacked.then((example) => example.dispose()).catch(() => {});
  }
}

function end({ studio, play }: Running): void {
  play.close();
  wear(studio.snapshot().look);
  studio.close();
}
