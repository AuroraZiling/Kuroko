import { type Accessor, type Signal, signal } from "nsh";
import { DEVICE_LANGUAGES, nativeSound, Player, type Session, speak, STAND_INS } from "kuroko-player-ui";

import type { Range } from "../native/types";
import type { Caret, Studio } from "../studio";
import { complain, say } from "../ui";
import { type Anchor, type Native, sessionOf } from "./session";

/** Studio's own words are in English, and so are those of the player's parts in it. */
export const STUDIO_LANGUAGE = "en";

/**
 * The whole game in Studio's window, in place of its workspaces: at once, from the edits as they are, and with every
 * later one. It has saves and a profile of its own, which Studio keeps. What a game's own TSX does is stood in for:
 * that runs in a program of its own only (`Playtest`).
 */
export class Play {
  readonly #studio: Studio;
  readonly #player: Signal<Player | null> = signal(null);
  #native: Native | null = null;
  /** Where the writer was in the script. */
  #from: Caret | null = null;
  #closed = false;

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  /** The game that is played; `null` while Studio shows its workspaces. */
  get player(): Accessor<Player | null> {
    return this.#player;
  }

  /** Plays the game from its title screen or, with `here`, from the line at the caret. */
  async start(here = false): Promise<void> {
    if (this.#native !== null) return;
    const studio = this.#studio;
    studio.settle();
    const { broken } = studio.snapshot();
    if (broken !== null) {
      say({ kind: "problem", title: "The game cannot be played yet", detail: broken });
      return;
    }
    const caret = studio.caret();
    this.#from = caret?.file === studio.scene() ? caret : null;
    try {
      const anchor = here && caret ? (studio.project.beatAt(caret.file, caret.at.line, caret.at.column) as Anchor | null) : null;
      const native = studio.project.rehearse();
      this.#native = native;
      const player = new Player({
        session: sessionOf(studio.project, native),
        sound: nativeSound(native as unknown as Session),
        url: (path) => studio.url(path),
        custom: STAND_INS,
        languages: DEVICE_LANGUAGES,
        onLanguage: speak,
      });
      // Nobody hears the title on the way to a line.
      if (anchor === null) studio.project.sound(native, true);
      await player.open();
      if (this.#closed) return this.#leave(player, native);
      if (anchor !== null) {
        studio.project.sound(native, true);
        player.remote({ op: "jump", anchor });
        if (player.screen() === "title") player.toTitle();
      }
      this.#player.set(player);
    } catch (error) {
      this.#native?.dispose();
      this.#native = null;
      speak(STUDIO_LANGUAGE);
      complain("The game was not started", error);
    }
  }

  /** Gives the game the latest edits. */
  update(): void {
    // While the files are no game, it stays as it was.
    if (this.#studio.snapshot().broken === null) this.#player()?.remote({ op: "reload" });
  }

  /** Back to the workspaces, with the caret at the line the story was at. */
  stop(): void {
    const [player, native, studio] = [this.#player(), this.#native, this.#studio];
    if (player === null || native === null) return;
    const { anchor } = native.report() as { anchor: Anchor | null };
    const told = player.screen() === "story" && anchor !== null;
    const place = told ? (studio.project.placeOf(anchor) as { file: string; range: Range } | null) : null;
    void this.#leave(player, native);
    const back = place ? { file: place.file, at: place.range.start } : this.#from;
    // The keyboard was the game's: the script takes it again.
    if (studio.workspace() === "script") back && studio.go(back.file, back.at);
    else if (place) studio.follow(place.file, place.range.start);
  }

  close(): void {
    this.#closed = true;
    const [player, native] = [this.#player(), this.#native];
    if (player !== null && native !== null) void this.#leave(player, native);
  }

  async #leave(player: Player, native: Native): Promise<void> {
    this.#native = null;
    this.#player.set(null);
    speak(STUDIO_LANGUAGE);
    player.stopSkip();
    player.dispose();
    await player.flush();
    native.dispose();
  }
}
