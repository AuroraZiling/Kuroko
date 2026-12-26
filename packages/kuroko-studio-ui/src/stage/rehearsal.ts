import { type Accessor, computed, type Signal, signal, untracked, type ViewRef } from "nsh";
import {
  type Backdrop,
  type CharacterSnapshot,
  nativeSound,
  Player,
  type Session,
  STAND_INS,
  type StageSnapshot,
  type StageState,
} from "kuroko-player-ui";

import { Later } from "../later";
import type { Aim, Point } from "../library/hand";
import { type Item, sourceOf, spaced } from "../library/items";
import type { Json, Position, Range } from "../native/types";
import { writeBelow } from "../script/passage";
import { settings } from "../settings";
import type { Answered, Caret, Studio } from "../studio";
import { complain, say } from "../ui";
import { t } from "../words";
import { aimOf, below } from "./aim";
import { type Anchor, type Native, sessionOf } from "./session";

/** Where a beat is written. */
interface Place {
  file: string;
  range: Range;
}

/** The key of a prop, out of what it is called among those on the stage; `null` for somebody. */
const propOf = (id: string) => (id.startsWith("prop:") ? id.slice("prop:".length) : null);

interface Report {
  anchor: Anchor | null;
  /** Whether the story leads there. */
  exact: boolean;
  /** Whether it is known that only conditions are in the way there. */
  barred: boolean;
  /** Whether a variable was set by hand on the way. */
  by_hand: boolean;
}

/** Where in the script a beat is, as people count: the scene's id, its part, and which of how many beats there. */
export interface Told {
  scene: string;
  label: string;
  number: number;
  of: number;
}

/** A beat that something is going to be written at, as it was when that began. */
export interface Held {
  /** `HeldBeat` of the project crate. */
  beat: Json;
  /** The studio's revision then. */
  revision: number;
}

/** What became of it since. */
type Traced = { now: "same" | "changed"; anchor: Anchor } | { now: "gone" | "unclear" };

/** A change of the script at a beat: what to say when it cannot be made, and the file as it is with it. */
interface Writing {
  failure: string;
  write: (anchor: Anchor) => unknown;
}

/** What is said at a beat, with its tags. */
export interface Words {
  text: string;
  /** Whether the beat is still on the stage. */
  here: () => boolean;
  /** Writes others into the script. Throws what is wrong with them. */
  write: (words: string) => void;
}

/** What has the words on the stage while the script is not beside it. */
export interface Aside {
  /** What a press on them does, in a few words. */
  does: () => string;
  /** The words that have this key among the texts of the game were pressed; `null` for words without an id. */
  press: (key: string | null) => void;
}

const keyOf = (anchor: Anchor) => `${anchor.scene}#${anchor.label}:${anchor.ordinal}`;

/** Why nothing is written at a beat that was held. */
const lostWhy = (now: "changed" | "gone" | "unclear"): string =>
  ({
    changed: t("The line was changed since, somewhere else."),
    gone: t("The line was taken out since, somewhere else."),
    unclear: t("The same line is there more than once, and the script was changed since."),
  })[now];

/** How long the caret takes, at most, to be where the rehearsal sent it. */
const ECHO_MS = 1000;
/** How long the arrow keys rest before the place is written. */
const NUDGED_MS = 500;

/** What a player keeps on their computer: a rehearsal has no saves and no profile. */
export const NOTHING_KEPT = {
  restore: async () => {},
  flush: async () => {},
  saves: async () => [],
  save: () => Promise.reject(new Error("a rehearsal has no saves")),
  load: () => Promise.reject(new Error("a rehearsal has no saves")),
  deleteSave: async () => {},
  autosave: async () => null,
  choiceSave: async () => null,
  markSave: () => Promise.reject(new Error("a rehearsal has no saves")),
  exportSaves: async () => null,
  importSaves: () => Promise.reject(new Error("a rehearsal has no saves")),
};

/**
 * The game on the stage beside the script. It shows the beat at the caret, and where it is led on, step by step or by
 * itself, the caret follows it.
 */
export class Rehearsal {
  readonly studio: Studio;
  readonly #player: Signal<Player | null> = signal(null);
  #native: Native | null = null;
  /** The studio's revision the session has. */
  #revision = -1;
  /** It goes on by itself or by a command, and the caret is to follow. */
  #led = false;
  /** The beats the caret was sent to, and when. */
  readonly #sent = new Map<string, number>();
  /** The language it is told in, where that is not the scripts'. */
  #told: string | null = null;
  #closed = false;
  /** Whether something else is to be heard now. */
  hushed: () => boolean = () => false;
  /** It fills the screen, and nothing is beside it. */
  readonly full: Signal<boolean> = signal(false);
  #handed = false;
  /** Whether the stage is on the screen. */
  inView(): boolean {
    return this.studio.staged();
  }
  /** The stage beside the page, while it is there. */
  view: ViewRef | null = null;
  /** Who is in the writer's hand, on the stage. */
  readonly held: Signal<string | null> = signal<string | null>(null);
  /** Something is over it that would not be seen there: a sound. */
  readonly targeted: Signal<boolean> = signal(false);
  readonly #aside = signal<Aside | null>(null);
  /** Where the arrow keys led somebody to, until that is written. */
  readonly #steps = new Later(NUDGED_MS);
  /** Who that is, and the beat it began at. */
  #nudged: { id: string; held: Held } | null = null;
  /** The beat on the stage, held as the session and the project agreed on it last. */
  #here: Held | null = null;
  /** What somebody on the stage is moved or sized at, for as long as that is only shown. */
  #gesture: Held | null = null;
  /** The session takes in a change: that leads nobody anywhere. */
  #catching = false;
  readonly #draft = signal<StageState | null>(null);
  readonly #ended = signal(false);
  /** The stage with the movement that is open below it. */
  readonly #moved: Accessor<StageState | null>;
  /** The beat on the stage; `null` before the story has begun. */
  readonly beat: Accessor<Told | null>;

  constructor(studio: Studio) {
    this.studio = studio;
    studio.motion.scene = () => this.scene();
    const line = computed((before: Caret | null | undefined): Caret | null => {
      // It changes with what the player sees, and with what is written above it.
      this.#player()?.view();
      studio.revision();
      const now = this.#anchor();
      const place = now && (studio.project.placeOf(now) as Place | null);
      if (place === null) return null;
      const { file, range } = place;
      return before?.file === file && before.at.line === range.start.line ? before : { file, at: range.start };
    });
    studio.staging = line;
    studio.values = () => this.values();
    studio.simulation = { run: (file, at, value) => this.answer(file, at, value), outcome: () => this.#answer()?.outcome ?? null, back: () => this.#unanswer() };
    this.#moved = computed(() => {
      const now = this.scene();
      const changes = now && !this.playing() ? studio.motion.changes(now) : null;
      return changes && { snapshot: { ...now!, ...changes }, cues: [], instant: true };
    });
    this.beat = computed(() => {
      // It changes with what the player sees.
      this.#player()?.view();
      const now = this.#anchor();
      if (now === null) return null;
      const label = studio.snapshot().scenes.find(({ id }) => id === now.scene)?.labels.find(({ id, beats }) => id === now.label && beats > 0);
      return { scene: now.scene, label: now.label, number: now.ordinal + 1, of: Math.max(label?.beats ?? 0, now.ordinal + 1) };
    });
  }

  /** The player on the stage; `null` while the files are no game yet. */
  get player(): Accessor<Player | null> {
    return this.#player;
  }
  /** The stage as it would be, while someone is moved on it, or shows a movement. */
  get draft(): Accessor<StageState | null> {
    return () => this.#draft() ?? this.#moved();
  }
  /** What came of the answer that a call was given, while the story has gone no further. */
  readonly #answered = signal<{ outcome: Answered; file: string; at: Position; call: string; view: unknown } | null>(null);

  /** The story is over: there is no next step. */
  get ended(): Accessor<boolean> {
    return this.#ended;
  }

  /**
   * The beat to show: the one at the caret. Where there is none, as above the first part of a scene or before the writer
   * was anywhere, it is the first one of the open scene, unless that scene is on the stage already.
   */
  #wanted(): Anchor | null {
    const { project } = this.studio;
    const at = this.#pointed();
    const scene = this.studio.sceneInfo();
    if (at !== null || scene === null || this.#anchor()?.scene === scene.id) return at;
    const first = scene.labels.find(({ beats }) => beats > 0);
    return first === undefined ? null : (project.beatAt(scene.file, first.line, 0) as Anchor | null);
  }

  /** Shows the beat at the caret, with the latest changes. */
  attend(): void {
    // The project is told soon, and this is called again.
    if (this.#closed || this.studio.writing) return;
    try {
      const player = this.#player() ?? this.#open();
      // What an answer led to is no longer so where the script is another one.
      if (untracked(this.studio.revision) !== this.#revision) this.#answered.set(null);
      const lost = this.#catchUp();
      // What was moved is moved in the line it was moved in.
      this.finish();
      const anchor = this.#wanted();
      if (anchor === null) return;
      const now = this.#anchor();
      if (now !== null && keyOf(now) === keyOf(anchor)) {
        if (lost) player.remote({ op: "jump", anchor });
        return;
      }
      // The caret is at a call that was given an answer, and the stage shows what comes of it.
      if (untracked(() => this.#answer())?.call === keyOf(anchor)) return;
      // The caret arrives where it was sent, and the story is further on.
      if (this.#led && performance.now() - (this.#sent.get(keyOf(anchor)) ?? -ECHO_MS) < ECHO_MS) return;
      this.#led = false;
      this.#stop();
      player.remote({ op: "jump", anchor });
    } catch (error) {
      // The panel of problems says why; the last picture stays.
      if (this.studio.snapshot().broken === null) complain(t("The rehearsal stopped"), error);
    }
  }

  /** Gives the session the latest changes, at the beat it is at. Whether what was played no longer leads there. */
  #catchUp(): boolean {
    const [player, revision] = [this.#player(), untracked(this.studio.revision)];
    if (player === null || revision === this.#revision) return false;
    const was = this.#here;
    this.#revision = revision;
    this.#catching = true;
    try {
      player.remote({ op: "reload" });
      // What is in the hand stays there: letting it go says whether it can be written.
      if (this.#gesture === null) this.#draft.set(null);
      // For a player any line with the same words will do. Whoever writes is still at this one.
      const [there, now] = [was && this.#trace(was), this.#anchor()];
      if (there !== null && "anchor" in there && now !== null && keyOf(there.anchor) !== keyOf(now)) player.remote({ op: "jump", anchor: there.anchor });
    } finally {
      this.#catching = false;
      this.#remember();
    }
    // The stage is as it was before the change. With values that were set by hand it is meant to be.
    const now = this.#report();
    return now?.exact === false && !now.by_hand;
  }

  /** Holds on to the beat on the stage. */
  #remember(): void {
    const anchor = this.#anchor();
    const beat = anchor && (this.studio.project.holdBeat(anchor) as Json);
    this.#here = beat === null ? null : { beat, revision: this.#revision };
  }

  /** The beat on the stage, for something that is written later. */
  #grip(): Held | null {
    if (this.#here === null) this.#remember();
    return this.#here;
  }

  #trace(held: Held): Traced {
    return this.studio.project.traceBeat(held.beat) as unknown as Traced;
  }

  /** The beat on the stage as the script has it now, after whatever was written into it; `null` where it has it no more. */
  #standing(): Anchor | null {
    const held = this.#grip();
    const there = held && this.#trace(held);
    return there !== null && "anchor" in there ? there.anchor : null;
  }

  /** Shows a place that somebody asked for, whatever goes on now. Whether the stage is there then. */
  show(file: string, at: Position): boolean {
    this.#led = false;
    this.#sent.clear();
    this.attend();
    const wanted = this.studio.project.beatAt(file, at.line, at.column) as Anchor | null;
    const now = this.#anchor();
    return wanted !== null && now !== null && keyOf(wanted) === keyOf(now);
  }

  /** Where the story on the stage is, for somebody who only sees the picture. */
  place(): { scene: string; label: string } | null {
    const now = this.#anchor();
    return now && { scene: now.scene, label: now.label };
  }

  #open(): Player {
    const { project } = this.studio;
    const native = project.rehearse();
    const player = new Player({
      session: sessionOf(project, native, NOTHING_KEPT),
      sound: nativeSound(native as unknown as Session),
      url: (path) => this.studio.url(path),
      custom: STAND_INS,
      onBeat: () => this.#heard(),
    });
    this.#native = native;
    this.#revision = this.studio.revision();
    player.setAway(true);
    this.#player.set(player);
    this.#remember();
    this.tell(this.#told);
    this.listen(settings().sound && !this.hushed());
    return player;
  }

  /** Where the story is, and whether it leads there. */
  #report(): Report | null {
    if (this.#native === null || this.#player()?.screen() !== "story") return null;
    return this.#native.report() as unknown as Report;
  }

  /** The beat on the stage. */
  #anchor(): Anchor | null {
    return this.#report()?.anchor ?? null;
  }

  /** A new beat is on the stage. */
  #heard(): void {
    const player = this.#player();
    this.#ended.set(player?.view()?.beat.type === "ended");
    if (this.#catching) return;
    this.#remember();
    const anchor = this.#anchor();
    if (!this.#led || anchor === null) return;
    const place = this.studio.project.placeOf(anchor) as Place | null;
    if (place === null) return;
    this.#sent.set(keyOf(anchor), performance.now());
    this.studio.follow(place.file, place.range.start);
  }

  /** Tells the story in another language of the game's, or as the scripts have it. */
  tell(tag: string | null): void {
    this.#told = tag;
    const player = this.#player();
    if (player !== null && player.preferences().language !== tag) player.setPreferences({ language: tag });
  }

  // Being led on

  #lead(go: (player: Player) => void): void {
    this.studio.settle();
    const player = this.#player();
    if (player === null) return;
    this.#catchUp();
    this.#led = true;
    go(player);
    this.#hold(player);
  }

  /** Whoever writes a choice reads it for as long as they like: its clock runs only where the story does. */
  #hold(player: Player): void {
    player.setAway(!player.auto());
  }

  /** Whether it goes on by itself. */
  playing(): boolean {
    return this.#player()?.auto() ?? false;
  }

  /** What a press does in the game: finishes the line, goes on, or stops what goes on by itself. */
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
    player?.setAway(true);
  }

  /** Lets it be heard, or not. The music starts where the story is. */
  listen(on: boolean): void {
    if (this.#native === null) return;
    this.studio.project.sound(this.#native, on);
    const anchor = this.#anchor();
    if (on && anchor !== null) this.#player()?.remote({ op: "jump", anchor });
  }

  /** Nobody looks: it stops and is silent. */
  rest(): void {
    this.#stop();
    this.listen(false);
  }

  // Who has what is on the stage

  /**
   * Whether what is on the stage is changed there, in the script. It is while the script is beside it: anywhere else
   * the stage is looked at, and only what is let go over it out of the lists goes into the script.
   */
  retouched(): boolean {
    return this.studio.scripting();
  }

  /** What has the words while the stage is only looked at; `null` where nothing does. */
  get aside(): Accessor<Aside | null> {
    return () => (this.retouched() ? null : this.#aside());
  }

  /** Gives the words on the stage to `aside`. Returns what ends that. */
  lend(aside: Aside): () => void {
    queueMicrotask(() => this.#aside.set(aside));
    return () =>
      queueMicrotask(() => {
        if (this.#aside() === aside) this.#aside.set(null);
      });
  }

  /** The words on the stage were pressed while something else than the script has them. */
  press(): void {
    this.#stop();
    this.studio.settle();
    const [anchor, aside] = [this.#anchor(), this.aside()];
    if (anchor === null || aside === null) return;
    // What has them is beside the stage, and takes the keyboard there.
    if (this.full()) {
      this.#handed = true;
      this.full.set(false);
    }
    aside.press(this.studio.project.textKey(anchor));
  }

  /** Whether the full screen was just left for something that has the keyboard now. Asked once, as it is left. */
  handed(): boolean {
    const handed = this.#handed;
    this.#handed = false;
    return handed;
  }

  /** Opens the script at the beat on the stage, where it can be changed. */
  open(): void {
    this.#stop();
    this.studio.settle();
    const anchor = this.#anchor();
    const place = anchor && (this.studio.project.placeOf(anchor) as Place | null);
    if (place === null) return this.studio.toScript();
    this.studio.look(place.file, place.range.start);
    this.studio.go(place.file, place.range.start);
  }

  // Changing the beat on the stage: what is changed holds from there on

  /** The stage as the script has it. */
  scene(): StageSnapshot | null {
    return this.#player()?.stage()?.snapshot ?? null;
  }

  /** Shows the stage with something changed, before it is written. */
  preview(changed: (now: StageSnapshot) => Partial<StageSnapshot>): void {
    const now = this.scene();
    if (now === null) return;
    this.#stop();
    this.#draft.set({ snapshot: { ...now, ...changed(now) }, cues: [], instant: true });
  }

  /** Shows a character or a prop standing at a point, before it is written. */
  carry(id: string, x: number, y: number): void {
    this.#sketch(id, { x, y });
  }

  /**
   * Moves a character or a prop by a step. The place is written once the keys rest, at the beat the first step was made
   * at: the story may be somewhere else by then.
   */
  nudge(id: string, x: number, y: number): void {
    if (!this.retouched()) return;
    if (this.#nudged !== null && this.#nudged.id !== id) this.finish();
    const held = this.#nudged?.held ?? this.#grip();
    if (held === null) return;
    this.#nudged = { id, held };
    this.held.set(id);
    this.carry(id, x, y);
    this.#steps.put(() => {
      this.#nudged = null;
      this.held.set(null);
      const { failure, write } = this.#placing(id, x, y);
      this.#change(failure, write, { held, id });
    });
  }

  /** Writes the place the arrow keys led to, without waiting for them to rest. */
  finish(): void {
    this.#steps.now();
  }

  /** Shows a prop in another size, before it is written: `scale` as the stage has it. */
  swell(id: string, scale: number): void {
    this.#sketch(id, { scale });
  }

  #sketch(id: string, changed: Partial<CharacterSnapshot>): void {
    this.#gesture ??= this.#grip();
    const sketched = (all: CharacterSnapshot[]) => all.map((other) => (other.id === id ? { ...other, ...changed } : other));
    this.preview(({ characters, props = [] }) => ({ characters: sketched(characters), props: sketched(props) }));
  }

  /** Forgets what was only shown. */
  letGo(): void {
    this.#gesture = null;
    this.#draft.set(null);
  }

  /** Writes `item`, out of the lists, into the script; `at` a place of the stage where that matters. Whether it could. */
  take(item: Item, at?: Point): boolean {
    switch (item.kind) {
      case "variable":
      case "font":
      case "ui":
        return false;
      case "effect":
      case "particle":
      case "transition":
      case "animation":
        writeBelow(this.studio, sourceOf(this.studio, item));
        return true;
    }
    if (this.#stands(item) && at === undefined) return true;
    const writing = this.#writing(item, at);
    if (writing === null) return false;
    this.#stop();
    this.studio.settle();
    if (at === undefined && this.#passed()) return false;
    // What is let go over the stage is meant for what is seen there.
    this.#gesture = null;
    return this.#change(writing.failure, writing.write);
  }

  /** What `take` would do without a place, said before it is done. */
  aim(item: Item): Aim {
    const { studio } = this;
    // It changes with the beat, with the caret and with what is written.
    this.#player()?.view();
    studio.revision();
    const anchor = this.#standing();
    const writing = this.#writing(item);
    if (anchor === null || writing === null) return below(studio, item);
    if (this.#stands(item)) return { does: "nothing", says: t("On the stage already") };
    try {
      const { file, text } = writing.write(anchor) as { file: string; text: string };
      const before = untracked(() => studio.buffer(file)?.text()) ?? text;
      return aimOf(studio, item, before, text, (studio.project.words(anchor) as string | null) ?? null);
    } catch {
      return below(studio, item);
    }
  }

  /** Whether the line on the stage is gone from the script: the stage follows it a moment later. */
  #passed(): boolean {
    return this.#anchor() !== null && this.#standing() === null;
  }

  /** Somebody without a word about their face, who is there. */
  #stands(item: Item): boolean {
    return item.kind === "character" && item.expression === undefined && (this.scene()?.characters.some(({ id }) => id === item.key) ?? false);
  }

  /** The change that puts `item` in at a beat; `null` for what goes below the line. */
  #writing(item: Item, at?: Point): Writing | null {
    const { project } = this.studio;
    const { key } = item;
    switch (item.kind) {
      case "variable":
      case "font":
      case "ui":
      case "effect":
      case "particle":
      case "transition":
      case "animation":
        return null;
      case "bg":
      case "cg":
        return this.#backing(item.kind, key);
      case "mask": {
        const shown = this.scene()?.backdrop;
        if (!shown) return null;
        return { failure: t("The transition was not written"), write: (anchor) => project.reveal(anchor, key, shown.kind, shown.key) };
      }
      case "character": {
        const there = this.scene()?.characters.some(({ id }) => id === key);
        if (there && item.expression !== undefined) return this.#expressing(key, item.expression);
        if (there && at !== undefined) return this.#placing(key, at.x, at.y);
        return { failure: t("Nobody came in"), write: (anchor) => project.enter(anchor, key, item.expression, at?.x, at?.y) };
      }
      case "prop": {
        const { x, y } = at ?? this.scene()?.props?.find((other) => propOf(other.id) === key) ?? { x: 0.5, y: 0.4 };
        return { failure: t("The prop was not written"), write: (anchor) => project.placeProp(anchor, key, x, y) };
      }
      default:
        return { failure: t("It was not written"), write: (anchor) => project.play(anchor, item.kind, key) };
    }
  }

  /** The story's variables at the beat on the stage, as scripts write them. */
  values(): { readonly [variable: string]: Json } {
    // They change with the beat.
    this.#player()?.view();
    return (this.#native?.variables() ?? {}) as { [variable: string]: Json };
  }

  /** Gives a variable another value from the line on the stage on. No file knows of it. */
  set(variable: string, value: Json): void {
    this.#stop();
    this.studio.settle();
    this.attend();
    this.#player()?.remote({ op: "set", name: variable, value });
  }

  #answer() {
    const given = this.#answered();
    return given !== null && this.#player()?.view() === given.view ? given : null;
  }

  /**
   * Answers the call at a place as its screen would, and shows where that leads. The caret stays there, and no file
   * knows of it. Whether the story took the answer.
   */
  answer(file: string, at: Position, value: Json): boolean {
    this.#stop();
    this.studio.settle();
    this.#answered.set(null);
    const there = this.show(file, at);
    const player = this.#player();
    const beat = player?.view()?.beat;
    if (!there || player === null || beat?.type !== "call") {
      say({ title: t("The story does not come to this call"), detail: t("Something above it has to lead here first.") });
      return false;
    }
    const [before, call] = [this.values(), keyOf(this.#anchor()!)];
    player.complete(beat.id, value);
    const view = player.view();
    if (view?.beat === beat) return false;
    const after = this.values();
    const names = [...new Set([...Object.keys(before), ...Object.keys(after)])].sort();
    const changed = names
      .filter((name) => JSON.stringify(before[name]) !== JSON.stringify(after[name]))
      .map((name) => ({ name, before: before[name] ?? null, after: after[name] ?? null }));
    this.#answered.set({ outcome: { value, changed }, file, at, call, view });
    return true;
  }

  /** The stage is at the call again, as it was before it was answered. */
  #unanswer(): void {
    const given = this.#answer();
    this.#answered.set(null);
    if (given !== null) this.show(given.file, given.at);
  }

  /**
   * How the stage came to be as it is, where a player would not see it like that: values were set by hand, or the way
   * here was forced, past conditions that never hold (`barred`), without any way (`cut off`), or for a reason nobody knows.
   */
  oddity(): "by hand" | "barred" | "cut off" | "forced" | null {
    // It changes with the beat.
    this.#player()?.view();
    const now = this.#report();
    if (now === null || now.anchor === null) return null;
    if (now.by_hand) return "by hand";
    if (now.exact) return null;
    if (now.barred) return "barred";
    const { scene, label } = now.anchor;
    const part = this.studio.snapshot().scenes.find(({ id }) => id === scene)?.labels.find(({ id }) => id === label);
    return part?.reachable === false ? "cut off" : "forced";
  }

  /** Forgets what was set by hand: the stage is as the story leads there. */
  unset(): void {
    this.#stop();
    const anchor = this.#anchor();
    if (anchor !== null) this.#player()?.remote({ op: "jump", anchor });
  }

  /** Writes where a character or a prop stands into the script: at the beat they were first carried at, if they were. */
  put(id: string, x: number, y: number): boolean {
    const { failure, write } = this.#placing(id, x, y);
    return this.#mine() && this.#change(failure, write, this.#begun(id));
  }

  /** What `id` is moved or sized at; `null` where that is done in one go. */
  #begun(id: string): { held: Held; id: string } | null {
    return this.#gesture && { held: this.#gesture, id };
  }

  #placing(id: string, x: number, y: number): Writing {
    const { project } = this.studio;
    const key = propOf(id);
    const write = (anchor: Anchor) => (key === null ? project.place(anchor, id, x, y) : project.placeProp(anchor, key, x, y));
    return { failure: t("The place was not written"), write };
  }

  /** The prop `key` is `size` of the stage high. */
  resize(key: string, size: number): boolean {
    return this.#mine() && this.#change(t("The size was not written"), (anchor) => this.studio.project.sizeProp(anchor, key, size), this.#begun(`prop:${key}`));
  }

  /** The prop `key` leaves. */
  away(key: string): boolean {
    return this.#mine() && this.#change(t("The prop did not leave"), (anchor) => this.studio.project.clearProp(anchor, key));
  }

  /** `character` wears something else, or stands in another way. */
  dress(character: string, what: "outfit" | "pose", name: string): boolean {
    return (
      this.#mine() &&
      this.#change(t("The change was not written"), (anchor) => this.studio.project.dress(anchor, character, what, name))
    );
  }

  /** `character` shows another expression. */
  express(character: string, expression: string): boolean {
    const { failure, write } = this.#expressing(character, expression);
    return this.#mine() && this.#change(failure, write);
  }

  #expressing(character: string, expression: string): Writing {
    return { failure: t("The expression was not written"), write: (anchor) => this.studio.project.express(anchor, character, expression) };
  }

  /** Another picture is behind everyone. */
  backdrop(kind: Backdrop["kind"], key: string): boolean {
    const { failure, write } = this.#backing(kind, key);
    return this.#mine() && this.#change(failure, write);
  }

  #backing(kind: Backdrop["kind"], key: string): Writing {
    return { failure: t("The picture was not written"), write: (anchor) => this.studio.project.backdrop(anchor, kind, key) };
  }

  /** Whether the script is there to be changed from the stage; what was only shown is gone where it is not. */
  #mine(): boolean {
    if (!this.retouched()) this.letGo();
    return this.retouched();
  }

  /**
   * Writes what is changed at a beat into the script: at the one on the stage, or at the one that was held when somebody
   * on it began to change. It goes to that very beat or nowhere: unlike a player, who may go on at the likeliest line.
   * Whether there is one.
   */
  #change(failure: string, change: (anchor: Anchor) => unknown, begun: { held: Held; id: string } | null = null): boolean {
    this.#stop();
    const held = begun?.held ?? this.#grip();
    this.studio.settle();
    if (held === null) return false;
    try {
      const there = this.#trace(held);
      // In one go it is the writer who changed the line, a moment ago. Between the first step and the last it is somebody else.
      const lost = !("anchor" in there) || (begun !== null && there.now === "changed") ? lostWhy(there.now as "changed") : begun && this.#left(begun, there.anchor);
      if (lost !== null) say({ kind: "problem", title: failure, detail: lost });
      else if ("anchor" in there) this.#write(change(there.anchor), there.anchor, begun === null);
    } catch (error) {
      complain(failure, error);
    }
    this.letGo();
    return true;
  }

  /** Why somebody or something that was taken at a beat cannot be put down there: they are not on the stage any more. */
  #left({ held, id }: { held: Held; id: string }, anchor: Anchor): string | null {
    if (held.revision === untracked(this.studio.revision)) return null;
    this.#catchUp();
    const [now, scene] = [this.#anchor(), this.scene()];
    if (now === null || scene === null || keyOf(now) !== keyOf(anchor)) return null;
    if ([...scene.characters, ...(scene.props ?? [])].some((other) => other.id === id)) return null;
    const prop = propOf(id);
    return t("%{name} is not on the stage there any more.", { name: prop === null ? (this.studio.character(id)?.name ?? id) : spaced(prop) });
  }

  /** The beat at the caret. */
  #pointed(): Anchor | null {
    const caret = this.studio.caret();
    return caret && (this.studio.project.beatAt(caret.file, caret.at.line, caret.at.column) as Anchor | null);
  }

  /** The caret goes to the beat with it, or only stays there: without `leads`, who has gone elsewhere is not brought back. */
  #write(changed: unknown, anchor: Anchor, leads = true): void {
    const { studio } = this;
    const { file, text } = changed as { file: string; text: string };
    const before = this.#pointed();
    studio.write(file, text, "tool");
    studio.settle();
    // An editor that is not in view leaves the caret where the beat was.
    const now = this.#pointed();
    const there = leads || (before !== null && keyOf(before) === keyOf(anchor));
    if (there && now !== null && keyOf(now) !== keyOf(anchor)) {
      const place = studio.project.placeOf(anchor) as Place | null;
      if (place !== null) studio.look(place.file, place.range.start);
    }
    this.attend();
  }

  /** The words of the beat on the stage, to be changed there; `null` where the script has none for it. */
  words(): Words | null {
    if (!this.retouched()) return null;
    this.#stop();
    this.studio.settle();
    const { project } = this.studio;
    let anchor = this.#standing();
    const text = anchor && project.words(anchor);
    if (anchor === null || text === null) return null;
    const key = keyOf(anchor);
    let mine = { beat: project.holdBeat(anchor) as Json, words: text };
    const own = this.#player()?.view()?.beat.type === "line";
    return {
      text,
      here: () => {
        const now = this.#anchor();
        return now !== null && keyOf(now) === key;
      },
      write: (words) => {
        this.studio.settle();
        const now = this.#trace({ beat: mine.beat, revision: 0 });
        if (now.now !== "same") throw new Error(lostWhy(now.now));
        if (project.words(now.anchor) !== mine.words) throw new Error(lostWhy("changed"));
        const place = project.placeOf(now.anchor) as Place | null;
        this.#write(project.say(now.anchor, words), now.anchor);
        // A beat is known by its words.
        const { line, column } = place?.range.start ?? { line: 0, column: 0 };
        anchor = (own && place !== null && (project.beatAt(place.file, line, column) as Anchor | null)) || now.anchor;
        mine = { beat: project.holdBeat(anchor) as Json, words: project.words(anchor) ?? words };
      },
    };
  }

  close(): void {
    this.finish();
    this.#closed = true;
    this.#player()?.dispose();
    this.#native?.dispose();
    this.#native = null;
  }
}
