import { type Accessor, type Signal, signal, type ViewRef } from "nsh";
import { nativeSound, Player, type Session, type StageState } from "kuroko-player-ui";

import type { Position, Range } from "../native/types";
import { settings } from "../settings";
import type { Studio } from "../studio";
import { complain } from "../ui";

/** A beat of the story: `BeatAnchor` of `kuroko-project`. */
interface Anchor {
  scene: string;
  label: string;
  ordinal: number;
}

const keyOf = (anchor: Anchor) => `${anchor.scene}#${anchor.label}:${anchor.ordinal}`;

/** How long the caret takes, at most, to be where the rehearsal sent it. */
const ECHO_MS = 1000;

type Native = ReturnType<Studio["project"]["rehearse"]>;

/** The game's session without what a player keeps on their computer: a rehearsal has no saves and no profile. */
function borrowed(native: Native, refresh: () => unknown): Session {
  const instead: { [method: string]: unknown } = {
    remote: (command: { op: string }) => (command.op === "reload" ? refresh() : native.remote(command)),
    restore: async () => {},
    flush: async () => {},
    saves: async () => [],
    save: () => Promise.reject(new Error("a rehearsal has no saves")),
    load: () => Promise.reject(new Error("a rehearsal has no saves")),
    deleteSave: async () => {},
  };
  return new Proxy(native, {
    get(target, name) {
      const own = instead[name as string];
      if (own !== undefined) return own;
      const value: unknown = Reflect.get(target, name, target);
      return typeof value === "function" ? value.bind(target) : value;
    },
  }) as unknown as Session;
}

/**
 * The game on the stage beside the script. It shows the beat at the caret, and where it is led on, step by step or by
 * itself, the caret follows it.
 */
export class Rehearsal {
  readonly #studio: Studio;
  readonly #player: Signal<Player | null> = signal(null);
  #native: Native | null = null;
  /** The studio's revision the session has. */
  #revision = -1;
  /** It goes on by itself or by a command, and the caret is to follow. */
  #led = false;
  /** The beats the caret was sent to, and when. */
  readonly #sent = new Map<string, number>();
  #closed = false;
  /** Whether something else is to be heard now. */
  hushed: () => boolean = () => false;
  /** The stage beside the script, while it is there. */
  view: ViewRef | null = null;
  readonly #draft = signal<StageState | null>(null);
  readonly #ended = signal(false);

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  /** The player on the stage; `null` while the files are no game yet. */
  get player(): Accessor<Player | null> {
    return this.#player;
  }
  /** The stage as it would be, while someone is moved on it. */
  get draft(): Accessor<StageState | null> {
    return this.#draft;
  }
  /** The story is over: there is no next step. */
  get ended(): Accessor<boolean> {
    return this.#ended;
  }

  /** Shows the beat at the caret, with the latest changes. */
  attend(): void {
    const { project, writing } = this.#studio;
    // The project is told soon, and this is called again.
    if (this.#closed || writing) return;
    try {
      const player = this.#player() ?? this.#open();
      const revision = this.#studio.revision();
      let lost = false;
      if (revision !== this.#revision) {
        this.#revision = revision;
        player.remote({ op: "reload" });
        this.#draft.set(null);
        // What was played no longer leads here: the stage is as it was before the change.
        lost = this.#report()?.exact === false;
      }
      const caret = this.#studio.caret();
      const anchor = caret && (project.beatAt(caret.file, caret.at.line, caret.at.column) as Anchor | null);
      if (anchor === null) return;
      const now = this.#anchor();
      if (now !== null && keyOf(now) === keyOf(anchor)) {
        if (lost) player.remote({ op: "jump", anchor });
        return;
      }
      // The caret arrives where it was sent, and the story is further on.
      if (this.#led && performance.now() - (this.#sent.get(keyOf(anchor)) ?? -ECHO_MS) < ECHO_MS) return;
      this.#led = false;
      this.#stop();
      player.remote({ op: "jump", anchor });
    } catch (error) {
      // The panel of problems says why; the last picture stays.
      if (this.#studio.snapshot().broken === null) complain("The rehearsal stopped", error);
    }
  }

  /** Shows a place that somebody asked for, whatever goes on now. Whether the stage is there then. */
  show(file: string, at: Position): boolean {
    this.#led = false;
    this.#sent.clear();
    this.attend();
    const wanted = this.#studio.project.beatAt(file, at.line, at.column) as Anchor | null;
    const now = this.#anchor();
    return wanted !== null && now !== null && keyOf(wanted) === keyOf(now);
  }

  /** Where the story on the stage is, for somebody who only sees the picture. */
  place(): { scene: string; label: string } | null {
    const now = this.#anchor();
    return now && { scene: now.scene, label: now.label };
  }

  #open(): Player {
    const { project } = this.#studio;
    const native = project.rehearse();
    const player = new Player({
      session: borrowed(native, () => project.refresh(native)),
      sound: nativeSound(native as unknown as Session),
      url: (path) => this.#studio.url(path),
      onBeat: () => this.#heard(),
    });
    this.#native = native;
    this.#revision = this.#studio.revision();
    this.#player.set(player);
    this.listen(settings().sound && !this.hushed());
    return player;
  }

  /** Where the story is, and whether it leads there. */
  #report(): { anchor: Anchor | null; exact: boolean } | null {
    if (this.#native === null || this.#player()?.screen() !== "story") return null;
    return this.#native.report() as { anchor: Anchor | null; exact: boolean };
  }

  /** The beat on the stage. */
  #anchor(): Anchor | null {
    return this.#report()?.anchor ?? null;
  }

  /** A new beat is on the stage. */
  #heard(): void {
    const player = this.#player();
    this.#ended.set(player?.view()?.beat.type === "ended");
    const anchor = this.#anchor();
    if (!this.#led || anchor === null) return;
    const place = this.#studio.project.placeOf(anchor) as { file: string; range: Range } | null;
    if (place === null) return;
    this.#sent.set(keyOf(anchor), performance.now());
    this.#studio.follow(place.file, place.range.start);
  }

  // Being led on

  #lead(go: (player: Player) => void): void {
    this.#studio.settle();
    const player = this.#player();
    if (player === null) return;
    this.#led = true;
    go(player);
  }

  /** What a press does in the game: finishes the line, or goes on. */
  step(): void {
    if (!this.#ended()) this.#lead((player) => (player.screen() === "title" ? player.start() : player.press()));
  }

  back(): void {
    this.#lead((player) => player.rollback(1));
  }

  /** Plays by itself, or stops. */
  play(): void {
    if (this.#ended()) return this.restart();
    this.#lead((player) => {
      if (player.screen() === "title") player.start();
      player.toggleAuto();
    });
  }

  /** From the very beginning. */
  restart(): void {
    this.#lead((player) => player.start());
  }

  #stop(): void {
    const player = this.#player();
    if (player?.auto()) player.toggleAuto();
  }

  /** Lets it be heard, or not. The music starts where the story is. */
  listen(on: boolean): void {
    if (this.#native === null) return;
    this.#studio.project.sound(this.#native, on);
    const anchor = this.#anchor();
    if (on && anchor !== null) this.#player()?.remote({ op: "jump", anchor });
  }

  /** Nobody looks: it stops and is silent. */
  rest(): void {
    this.#stop();
    this.listen(false);
  }

  // Moving someone

  /** Shows `character` standing at a point, before it is written. */
  carry(character: string, x: number, y: number): void {
    const now = this.#player()?.stage();
    if (!now) return;
    this.#stop();
    const characters = now.snapshot.characters.map((other) => (other.id === character ? { ...other, x, y } : other));
    this.#draft.set({ snapshot: { ...now.snapshot, characters }, cues: [], instant: true });
  }

  /** Forgets where someone was carried to. */
  letGo(): void {
    this.#draft.set(null);
  }

  /** Writes where `character` stands into the script. */
  put(character: string, x: number, y: number): void {
    const studio = this.#studio;
    studio.settle();
    const anchor = this.#anchor();
    if (anchor === null) return this.letGo();
    try {
      const { file, text } = studio.project.place(anchor, character, x, y) as { file: string; text: string };
      studio.write(file, text, "tool");
      studio.settle();
    } catch (error) {
      this.letGo();
      complain("The place was not written", error);
    }
  }

  close(): void {
    this.#closed = true;
    this.#player()?.dispose();
    this.#native?.dispose();
    this.#native = null;
  }
}
