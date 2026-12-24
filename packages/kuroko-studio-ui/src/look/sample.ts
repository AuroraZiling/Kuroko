import { follow, nativeSound, Player, type Session, STAND_INS } from "kuroko-player-ui";

import { NOTHING_KEPT } from "../stage/rehearsal";
import { type Native, sessionOf } from "../stage/session";
import type { Studio } from "../studio";
import { t } from "../words";

const words = () => ({
  line: t("This is what a line of the story looks like. It is long enough to go on in a second row, and shows how much room the words have."),
  options: [t("Stay a little longer"), t("Go home before it rains")],
});

/** The beats of the story, found by their place: something is said, and something is chosen. */
const BEATS = { line: 0, choice: 1 } as const;

/** A story of two beats in the look of the game: its screens can be seen without going to a place that has them. */
export class Sample {
  readonly player: Player;
  readonly #native: Native;

  /** Throws what is wrong with a game that cannot be read. */
  constructor(studio: Studio) {
    const { project } = studio;
    const { line, options } = words();
    const native = project.rehearseSample(line, options);
    this.#native = native;
    const remote = (command: { op: string }) => {
      const { line, options } = words();
      return command.op === "reload" ? project.refreshSample(native, line, options) : native.remote(command);
    };
    project.sound(native, false);
    this.player = new Player({
      session: sessionOf(project, native, { ...NOTHING_KEPT, remote }),
      sound: nativeSound(native as unknown as Session),
      url: (path) => studio.url(path),
      custom: STAND_INS,
    });
    // No clock runs for its choice.
    this.player.setAway(true);
    follow(studio.revision, () => studio.snapshot().broken === null && this.player.remote({ op: "reload" }));
  }

  show(beat: keyof typeof BEATS): void {
    this.player.remote({ op: "jump", anchor: { scene: "sample", label: "start", ordinal: BEATS[beat], text_hash: "" } });
  }

  close(): void {
    this.player.dispose();
    this.#native.dispose();
  }
}
