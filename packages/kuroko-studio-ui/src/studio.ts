import { type Accessor, batch, computed, type Signal, signal, untracked } from "nsh";
import type { Keyframes } from "kuroko-player-ui";
import { StudioProject } from "kuroko/studio";

import { stageOpen } from "./arrangement";
import { Buffer, type Origin } from "./buffer";
import { Comparing } from "./comparing";
import { clashing, equal, type Field, fieldsBetween, pruned, valueAt } from "./fields";
import { naming, urlOf } from "./files";
import { reviewed } from "./languages/tongues";
import { writeWaiting } from "./later";
import { Arriving, type Placed, type Receiver, type Taken, type There } from "./library/arriving";
import { type Dress, layersOf, spriteOf } from "./library/faces";
import { Hand } from "./library/hand";
import { type FileKind, FILES as FILE_KINDS, spaced } from "./library/items";
import { Listener } from "./library/listener";
import { Library } from "./library/shown";
import { Viewer } from "./library/looking";
import { Titling } from "./look/titling";
import { Memory } from "./memory";
import { Motion } from "./motion/motion";
import { takeCalls, takeDirectives } from "./native/script";
import type { Answer, AssetKind, AssetUses, Changes, CharacterCard, Collection, Compared, ContentRecord, DocNode, Flow, Found, Json, Naming, Outcome, Position, RecordUses, Saved, SceneInfo, Snapshot, VariableUse, VariableUses } from "./native/types";
import { found, left, type Mark, NOWHERE, type Place, type Spot, spotAt, type Trail, turned } from "./places";
import { References } from "./references";
import { settings } from "./settings";
import { type Commands, complain, focusNext, say } from "./ui";
import { listed } from "./wording";
import { t, tn } from "./words";
import { opened, shows, varies } from "./world/stacking";
import type { Pasting } from "./script/pasting";

/** The workspaces: the script beside its stage, the story as a map, what it is made of, and how it looks. */
export type View = "write" | "map" | "bible" | "look";
/** The parts of the Bible. */
export type Section = "cast" | "notes" | "records" | "pictures" | "sound" | "variables" | "languages";
/** What the drawer beside the script has: the way through the story, and what is put into it. */
export type DrawerPart = "outline" | "cast" | "assets";
/** The parts of the look. */
export type LookPart = "theme" | "title" | "screens" | "screen" | "again";
/** What is open of the languages: how much there is, the texts or the voices of one. */
export interface Tongue {
  part: "numbers" | "texts" | "voices";
  /** The language's tag; for the numbers it does not matter. */
  tag: string;
}
/** What is wrong with the game, and the files it lacks. */
export type ChecksPart = "problems" | "missing";
/** What is made in a dialog of its own. */
export type Made = "scene" | "character" | "page" | "entry" | "movement";
export type ScriptMode = "visual" | "source";

const VIEWS: readonly View[] = ["write", "map", "bible", "look"];
const SECTIONS: readonly Section[] = ["cast", "notes", "records", "pictures", "sound", "variables", "languages"];
const LOOKS: readonly LookPart[] = ["theme", "title", "screens", "screen", "again"];
const DRAWERS: readonly DrawerPart[] = ["outline", "cast", "assets"];

/** The kinds of files that are pictures. */
const PICTURED: readonly AssetKind[] = ["bg", "cg", "prop", "mask", "ui", "sprite", "face"];

/** The parts of the look that the stage shows. The others have a picture of their own. */
const ON_STAGE: readonly LookPart[] = ["theme", "screen", "again"];

/** An editor, for who is not in it. */
export interface Editing {
  /** Takes the last change back, or does it again. */
  retrace: (again: boolean) => void;
  /** Writes a tag of a line where the caret is. Whether it is in one. */
  type?: (tag: string) => boolean;
  /** Writes blocks of a scene below what the caret is in. It is one change to take back. */
  put?: (blocks: readonly DocNode[]) => void;
  /** What can be done with what the caret is in. */
  commands?: () => Commands;
  /** The text it is for, and where the caret is in that. */
  file: string;
  caret: () => { at: Position; mark: Mark | null } | null;
}

/** A place in a file to look at. `id` tells two visits of one place apart. */
export interface Visit {
  id: number;
  file: string;
  at: Position;
  /** The keyboard goes there too. */
  focus: boolean;
  /** Exactly where in the line, for somebody who was there. */
  mark: Mark | null;
}

/** A caret in a scene. */
export interface Caret {
  file: string;
  at: Position;
}

/** A change made with controls: a file as it was, and as it is with it. */
interface Edit {
  file: string;
  /** What it belongs to: changes of one place are taken back in the order they were made, whatever file they are in. */
  place: string;
  before: string;
  after: string;
}

/** Something that was done to several files at once, pictures and sounds among them. */
interface Step {
  /** What the project knows it by. */
  step: number;
  place: string;
  files: readonly string[];
  /** What was in the editor by then. */
  written: string | null;
  /** The script was written with it, and goes with it: what that was before, and with it. */
  joined?: { before: string | null; after: string | null };
}

type Change = Edit | Step;

/** The place of what is done to the files of the game wherever they are listed. */
const FILES = "files";
/** How many of them are kept to be taken back. */
const KEPT = 100;

/** A value to be set, and what it was when the change began, unless that is what it is now. */
export type Setting = Omit<Field, "from"> & { from?: Json };

/** The files that are changed value by value. */
type Valued = "theme.json" | "kuroko.json";

/** What the answer of a call leads to, up to the next line. */
export interface Answered {
  value: Json;
  /** The variables that are others by then. */
  changed: { name: string; before: Json; after: Json }[];
}

/** Tries what a call can answer, on the stage alone. */
export interface Simulation {
  run: (file: string, at: Position, value: Json) => void;
  /** What came of the last answer, while the stage still shows it. */
  outcome: () => Answered | null;
  /** Shows the call again. */
  back: () => void;
}

/** Something that two have changed: the writer says whose it is to be. Nothing is written until then. */
export interface Question {
  title: string;
  message: string;
  /** What the button says that goes on with the writer's own. */
  action: string;
  /** What the other one says, where that is not taking theirs. */
  cancel?: string;
  mine: () => void;
}

/** A record that is to be made. */
export interface Adding {
  collection: string;
  /** What it is called, as far as that is known. */
  title?: string;
  /** What is done with it once it is there, in place of opening it. */
  then?: (id: string) => void;
}

/** How long the writer rests before the game is read again. */
const REST_MS = 200;
/** Whoever is on another tab again after so many milliseconds only passed the one before. */
const PASSING_MS = 600;

/** The scene the story starts with. */
const entryOf = (scenes: readonly SceneInfo[]): string | null => (scenes.find((scene) => scene.entry) ?? scenes[0])?.file ?? null;

/** Whether two places are one to somebody who looks: a caret that only moved is no other place. */
function same(one: Place, other: Place): boolean {
  const seen = ({ view, section, lookPart, tongue, scene, person, page, collection, record }: Place) => {
    const part = section === "cast" ? person : section === "notes" ? page : section === "records" ? `${collection} ${record}` : section === "languages" ? `${tongue.part} ${tongue.tag}` : "";
    return view === "write" ? scene : view === "bible" ? `${section} ${part}` : view === "look" ? lookPart : "";
  };
  return one.view === other.view && seen(one) === seen(other);
}

/** The fields that are not what they are to become already, as the project takes them. */
const changing = (now: Json, fields: readonly Field[]) =>
  fields.filter(({ path, to }) => !equal(valueAt(now, path), to)).map(({ path, to }) => [[...path], to]);

/** A file of values as it is. One that cannot be read has none. */
function read(text: string | null): Json {
  try {
    return JSON.parse(text ?? "{}") as Json;
  } catch {
    return {};
  }
}

/**
 * One open game. The truth is on disk; what is not saved yet is in a `Buffer` per file, which the project is told of
 * once the writer rests. Everything the panels show comes from `snapshot`.
 */
export class Studio {
  readonly project: StudioProject;
  readonly #snapshot: Signal<Snapshot>;
  readonly #revision = signal(0);
  readonly #buffers = new Map<string, Buffer>();
  /** Counts how often parts of the story map were moved. */
  readonly #arranged = signal(0);
  readonly #visit = signal<Visit | null>(null);
  #rest: number | undefined;
  #closed = false;
  #editing: Editing | null = null;
  /** What was changed with controls, and what was taken back of it. */
  readonly #done: Change[] = [];
  readonly #undone: Change[] = [];
  /** Counts the changes of both. */
  readonly #turned = signal(0);
  /** What is dragged out of the lists. */
  readonly hand = new Hand();
  readonly listener: Listener;
  readonly library = new Library(this);
  readonly viewer = new Viewer();
  /** Two versions of a file, and which stays. */
  readonly comparing = new Comparing(this);
  /** What the title screen is tried with. */
  readonly titling = new Titling(this);
  /** The movement that is open below the stage. */
  readonly motion: Motion;

  /** Where the writer was in each part of the game when it was open last. */
  readonly memory: Memory;
  /** Where the caret was in each text that was open, for when it is opened again. */
  readonly #carets = new Map<string, { at: Position; mark: Mark | null }>();
  /** Where the caret was in the script when that was left. */
  readonly #left = signal<Spot | null>(null);
  readonly #trail = signal<Trail>(NOWHERE);
  #jumping = false;
  /** When a tab was opened last. */
  #passed = 0;
  /** The keyboard goes to what is open now. */
  arrived: () => void = () => {};

  /** What stays beside the script to be read. */
  readonly references: References;

  /** Files on their way in that the writer has to be asked about. */
  readonly arriving = new Arriving(() => this.#sync());

  // Where the writer is

  readonly view = signal<View>("write");
  /** The part of the Bible that is open. */
  readonly section = signal<Section>("cast");
  /** The part of the drawer that is open. */
  readonly drawer = signal<DrawerPart>("outline");
  readonly mode = signal<ScriptMode>("visual");
  /** The page has all of Write to itself, until something is asked for beside it. */
  readonly alone = signal(false);
  /** The stage was asked for over a text, in a window that has little room for both. */
  readonly peeking = signal(false);
  /** The line that the stage shows; `null` where none is on it. */
  staging: () => Caret | null = () => null;
  /** What the variables are at that line. */
  values: () => { readonly [variable: string]: Json } = () => ({});
  /** Answers calls on the stage, as their screens would. */
  simulation: Simulation | null = null;
  readonly scene: Signal<string | null>;
  readonly caret = signal<Caret | null>(null);
  /** The character whose card is open, by id. */
  readonly person: Signal<string | null>;
  /** The page of the notes that is open, by file. */
  readonly page: Signal<string | null>;
  /** The collection that is open, and which of its records. */
  readonly collection = signal<string | null>(null);
  readonly record = signal<string | null>(null);
  /** A record that is to be made. */
  readonly adding = signal<Adding | null>(null);
  /** The part of the look that is open. */
  readonly lookPart = signal<LookPart>("theme");
  /** The part of the languages that is open. */
  readonly tongue = signal<Tongue>({ part: "numbers", tag: "" });
  /** The part of the checks that is open. */
  readonly checks = signal<ChecksPart>("problems");
  /** Whether the checks are open below. A game always opens without them: they are asked for. */
  readonly checking = signal(false);
  /** What the writer is asked about, to make one. */
  readonly making = signal<Made | null>(null);
  /** What the next one of these is called, as far as it is known where it was asked for. */
  readonly called = signal("");
  /** A text that is to become lines of the script, while the writer looks at what it becomes. */
  readonly pasting = signal<Pasting | null>(null);
  /** Counts how often the keyboard went to the details of the caret. */
  readonly detailed = signal(0);
  /** What only the writer can decide, while they are asked. */
  readonly question = signal<Question | null>(null);

  constructor(project: StudioProject) {
    this.project = project;
    const snapshot = project.snapshot() as unknown as Snapshot;
    takeDirectives(snapshot.directives);
    takeCalls(snapshot.calls);
    this.#snapshot = signal(snapshot);
    this.listener = new Listener(snapshot.folder);
    this.motion = new Motion(this);
    const { scenes, characters, lore } = snapshot;
    this.scene = signal(entryOf(scenes));
    this.person = signal(characters[0]?.id ?? null);
    this.page = signal([...lore, ...snapshot.glossary][0]?.file ?? null);
    this.collection.set(snapshot.collections[0]?.name ?? null);
    this.record.set(snapshot.collections[0]?.records[0]?.id ?? null);
    this.memory = new Memory(snapshot.folder);
    const last = this.memory.recall<Place>("place");
    this.references = new References(this);
    if (last !== null) this.#takeUp(last);
    this.memory.attend("place", () => this.here() as unknown as Json);
    const restored = project.restored();
    if (restored.length > 0) {
      say({ title: t("Unsaved edits are back"), detail: t("Studio ended before they were saved: %{restored}", { restored: listed(restored) }) });
    }
    void project
      .follow((changes) => this.#take(changes as unknown as Changes))
      .catch((error: unknown) => complain(t("Changes made by other programs are not noticed"), error));
  }

  get snapshot(): Accessor<Snapshot> {
    return this.#snapshot;
  }
  /** Counts what the project was told. */
  get revision(): Accessor<number> {
    return this.#revision;
  }
  /** The place to show, for the panel that has its file. */
  get visit(): Accessor<Visit | null> {
    return this.#visit;
  }

  /** Whether the script is in front of the writer. The Bible makes room for it while something is dragged out of it. */
  scripting(): boolean {
    return this.view() === "write" || (this.view() === "bible" && this.hand.holding());
  }

  /** Whether the stage stands beside what is open. */
  staged(): boolean {
    if (this.view() === "look") return ON_STAGE.includes(this.lookPart());
    if (this.view() === "bible") return this.hand.holding() ? settings().stage : reviewed(this) !== null && stageOpen(this);
    return this.view() === "write" && stageOpen(this);
  }

  /** The scene that is open. */
  sceneInfo(): SceneInfo | null {
    const file = this.scene();
    return this.#snapshot().scenes.find((scene) => scene.file === file) ?? null;
  }

  character(id: string): CharacterCard | undefined {
    return this.#snapshot().characters.find((character) => character.id === id);
  }

  /** What the game has of a collection. */
  collectionOf(name: string): Collection | null {
    return this.#snapshot().collections.find((collection) => collection.name === name) ?? null;
  }

  recordOf(collection: string, id: string): ContentRecord | null {
    return this.collectionOf(collection)?.records.find((record) => record.id === id) ?? null;
  }

  /** Where to load a file of the game from. */
  url(file: string): string {
    const { folder: root, copies } = this.#snapshot();
    // NSH keeps a picture by its file, whatever is there now: one that was replaced has a copy.
    return urlOf(`${root}/${copies[file] ?? file}`);
  }

  // Texts

  /** The text of a file, to edit and to watch; `null` when there is no such file. */
  buffer(file: string): Buffer | null {
    const known = this.#buffers.get(file);
    if (known) return known;
    const text = this.project.text(file);
    if (text === null) return null;
    const buffer = new Buffer(file, text, this.project.version(file) ?? 0);
    this.#buffers.set(file, buffer);
    return buffer;
  }

  write(file: string, text: string, origin: Origin): void {
    const buffer = this.buffer(file);
    if (buffer === null || !buffer.write(text, origin)) return;
    buffer.pending = true;
    clearTimeout(this.#rest);
    this.#rest = setTimeout(() => this.settle(), REST_MS);
  }

  /** Whether something was written that the project does not know. */
  get writing(): boolean {
    return [...this.#buffers.values()].some((buffer) => buffer.pending);
  }

  /** Tells the project what was written since, also what still waits to be. */
  settle(): void {
    writeWaiting();
    let changed = false;
    for (const buffer of this.#buffers.values()) {
      buffer.collect();
      if (!buffer.pending) continue;
      buffer.pending = false;
      try {
        changed = this.project.edit(buffer.file, buffer.version, buffer.text()) || changed;
        // From here on the project keeps the two apart.
        buffer.version = this.project.version(buffer.file) ?? buffer.version;
      } catch (error) {
        complain(t("%{file} was not changed", { file: buffer.file }), error);
      }
    }
    // Collecting may have asked for another round.
    clearTimeout(this.#rest);
    this.#rest = undefined;
    if (changed) this.#refresh();
  }

  /** Saves a file, or every file. Whether nothing is left unsaved. */
  save(file?: string): boolean {
    this.settle();
    const unsaved = this.#snapshot().unsaved;
    if (file === undefined ? unsaved.length === 0 : !unsaved.includes(file)) return true;
    const { conflicts, errors } = this.project.save(file) as unknown as Saved;
    for (const error of errors) complain(t("Not saved"), error);
    // One that is found only now has not been put off yet.
    this.comparing.news(conflicts.filter((conflict) => !this.#snapshot().conflicts.includes(conflict)));
    this.#refresh();
    return conflicts.length === 0 && errors.length === 0;
  }

  /** Saves what is to be written over: these files, or every one. Where that has to wait for the writer, it says for what. */
  #ready(files?: Iterable<string>): boolean {
    const saved = files === undefined ? this.save() : [...files].map((file) => this.save(file)).every(Boolean);
    const conflicts = this.#snapshot().conflicts;
    const file = files === undefined ? conflicts[0] : [...files].find((file) => conflicts.includes(file));
    if (!saved && file !== undefined) {
      this.comparing.recall();
      this.comparing.tell({
        kind: "problem",
        title: t("Nothing was changed yet"),
        detail: t("Another program changed %{file} too. Choose a version of it first.", { file }),
        action: { label: t("Compare…"), run: () => this.comparing.show(file) },
      });
    }
    return saved;
  }

  // Two versions of a file

  /** Both versions of a file that another program changed too, as they are now; `null` where there is nothing to decide. */
  compare(file: string): Compared | null {
    let compared: Compared | null = null;
    this.#do(t("The versions of %{file} could not be compared", { file }), () => {
      compared = this.project.compare(file) as unknown as Compared | null;
    });
    // They may have come to the same.
    if (compared === null) this.#reread([file]);
    return compared;
  }

  /** The file beside the version `copy` of it that was kept; `null` where that failed. */
  compareKept(copy: string, file: string): Compared | null {
    let compared: Compared | null = null;
    this.#do(t("The versions of %{file} could not be compared", { file }), () => {
      compared = this.project.compareKept(copy, file) as unknown as Compared;
    });
    return compared;
  }

  /** Settles a file that another program changed too, as `compare` saw it. It can be taken back. */
  resolve(file: string, mine: boolean, seen: string): Outcome | null {
    let outcome: Outcome | null = null;
    this.#do(t("%{file} was not settled", { file }), () => {
      outcome = this.project.resolve(file, mine, seen) as unknown as Outcome;
    });
    this.#reread([file]);
    this.#stepped();
    return outcome;
  }

  /** Puts the version `copy` of a file that was kept back into its place, as `compareKept` saw both. */
  putBack(copy: string, file: string, seen: string): Outcome | null {
    return this.#whole<Outcome>(t("%{file} was not put back", { file }), (project) => project.restore(copy, file, seen));
  }

  /**
   * What the window's keys do, by keystroke. The visual editor takes every key while it has the focus, and hands
   * these on.
   */
  shortcuts: { readonly [keystroke: string]: () => void } = {};

  /** Takes the last change to what is in view back, or does it `again`, wherever the keyboard is. */
  retrace(again: boolean): void {
    // What was done last may still be waiting. Where the writer is asked about it, it is not done yet.
    this.settle();
    if (this.question() !== null) return;
    // Of a movement only what is in view: elsewhere, or with the checks over it, something else is meant.
    if (this.view() === "write" && !this.checking() && this.motion.retrace(again)) return;
    const place = this.#place();
    if (place !== FILES) return this.#retake(place, again);
    // A file came in after the last words were written: it goes before they do.
    const last = (again ? this.#undone : this.#done).findLast((change) => change.place === FILES);
    if (this.joined(again)) return this.#turnJoined(last as Step, again);
    if (last !== undefined && "step" in last && (this.#editing === null || last.written === this.#written())) return this.#retake(FILES, again);
    this.#editing?.retrace(again);
  }

  /** Whether what is taken back next, or done `again`, is the script together with files of the game. */
  joined(again: boolean): boolean {
    this.#turned();
    const last = (again ? this.#undone : this.#done).findLast((change) => change.place === FILES);
    if (this.view() !== "write" || last === undefined || !("step" in last) || last.joined === undefined) return false;
    return this.#written() === (again ? last.joined.before : last.joined.after);
  }

  /** Takes both back, or does both again: the files have to be there before the script speaks of them. */
  #turnJoined(step: Step, again: boolean): void {
    const [from, to] = again ? [this.#undone, this.#done] : [this.#done, this.#undone];
    if (again) {
      if (this.#turn(step, from, to, true)) this.#editing?.retrace(true);
      return;
    }
    this.#editing?.retrace(false);
    if (!this.#turn(step, from, to, false)) this.#editing?.retrace(true);
  }

  /**
   * Changes files of the game, and then the script: `write` says what is written with what came of the first. Both are one
   * change to take back. Whether they were changed.
   */
  together<T>(failure: string, change: (project: StudioProject) => unknown, write: (done: T) => void): boolean {
    const done = this.#whole<T>(failure, change);
    if (done === null) return false;
    const step = this.#done.at(-1);
    const before = this.#written();
    write(done);
    this.settle();
    if (step !== undefined && "step" in step) step.joined = { before, after: this.#written() };
    this.#turned.update((times) => times + 1);
    return true;
  }

  /** Writes blocks of a scene below what the caret is in, in the editor that is open. */
  put(blocks: readonly DocNode[]): void {
    this.toScript();
    this.#editing?.put?.(blocks);
  }

  /** What is changed where the writer is. */
  #place(): string {
    if (this.view() === "look") return "look";
    if (this.view() === "bible" && this.section() === "cast") return `characters/${this.person()}.yaml`;
    return FILES;
  }

  #written(): string | null {
    const file = this.view() === "bible" ? this.page() : this.scene();
    return file === null ? null : (this.buffer(file)?.text() ?? null);
  }

  /** The same for what is changed with controls, in one `place`. */
  #retake(place: string, again: boolean): void {
    this.settle();
    const [from, to] = again ? [this.#undone, this.#done] : [this.#done, this.#undone];
    const at = from.findLastIndex((change) => change.place === place);
    if (at === -1) return;
    const change = from[at]!;
    if ("step" in change) return void this.#turn(change, from, to, again);
    const { file } = change;
    const [was, next] = again ? [change.before, change.after] : [change.after, change.before];
    this.#sync();
    const now = this.project.text(file);
    const failure = t("It was not taken back");
    if (now === was) {
      from.splice(at, 1);
      this.#do(failure, () => {
        this.project.edit(file, this.project.version(file) ?? 0, next);
        this.project.save(file);
      });
      this.#reread([file]);
      to.push(change);
      return;
    }
    // Somebody else went on from there: what they wrote stays. Only what this change did is done back, value by value,
    // and where the file is not made of values, what was before it is out of reach.
    if (now === null || (file !== "theme.json" && file !== "kuroko.json")) {
      from.splice(0, from.length, ...from.filter((other) => "step" in other || other.file !== file));
      say({ title: failure, detail: t("%{file} was changed since, somewhere else.", { file }) });
      return;
    }
    const fields = fieldsBetween(read(was), read(next));
    const retake = () => {
      const before = this.project.text(file)!;
      const values = changing(read(before), pruned(read(before), fields));
      const done = this.#do(failure, () => this.project.setValues(file, values as Json));
      this.#reread([file]);
      const after = this.project.text(file)!;
      const there = from.indexOf(change);
      if (!done || there === -1) return;
      from.splice(there, 1);
      to.push({ ...change, ...(again ? { before, after } : { before: after, after: before }) });
    };
    const others = clashing(read(now), fields);
    if (others.length === 0) return retake();
    this.#ask(file, others, read(now), again ? t("Do it again all the same") : t("Take it back all the same"), retake);
  }

  /** Takes back what was done to several files, or does it again: all of it, or nothing. */
  #turn(change: Step, from: Change[], to: Change[], again: boolean): boolean {
    // Of the texts among them the disk has the last word.
    if (!this.#ready(change.files)) return false;
    from.splice(from.indexOf(change), 1);
    const done = this.#do(t("It was not taken back"), () => this.project.turnStep(change.step, again));
    this.#reread([...this.#buffers.keys()]);
    if (!done) return false;
    to.push({ ...change, written: this.#written() });
    this.#turned.update((times) => times + 1);
    this.onDisk(change.files);
    if (change.place === FILES) say({ kind: "done", title: again ? t("Done again") : t("Taken back"), detail: change.files.join("\n") });
    return true;
  }

  /** Keeps a change to be taken back. */
  #keep(change: Change): void {
    this.#done.push(change);
    this.#done.splice(0, this.#done.length - KEPT);
    this.#undone.splice(0, this.#undone.length, ...this.#undone.filter(({ place }) => place !== change.place));
    this.#turned.update((times) => times + 1);
  }

  /** Takes in what is on the disk now, whether or not somebody told of it. */
  #sync(): void {
    const changes = this.project.sync() as unknown as Changes;
    if (changes.files.length > 0 || changes.conflicts.length > 0 || changes.listing) this.#take(changes);
  }

  /** Asks whether what the writer does is to go over what somebody else made of the same values. */
  #ask(file: string, fields: readonly Field[], now: Json, action: string, mine: () => void, what?: string): void {
    const told = (value: Json) => (value === null ? t("nothing||no value") : Array.isArray(value) && value.every((item) => typeof item !== "object") ? value.join(", ") : typeof value === "string" ? value : JSON.stringify(value));
    this.question.set({
      title: t("Somebody else changed this too"),
      message: fields
        .map(({ path, to }) => t("%{file} has %{theirs} for %{what} now. Yours is %{mine}.", { file, theirs: told(valueAt(now, path)), what: what === undefined ? path.join(".") : `${what} (${path.at(-1)})`, mine: told(to) }))
        .join("\n"),
      action,
      mine,
    });
  }

  /**
   * Sets values of a file and leaves everything else that is in it by now. Where somebody else has changed one of them
   * since the change began, the writer is asked first. Whether they are set.
   */
  setFields(file: Valued, failure: string, settings: readonly Setting[], what?: string): boolean {
    this.settle();
    const known = read(this.project.text(file));
    const fields = settings.map(({ path, to, from }) => ({ path, to, from: from === undefined ? valueAt(known, path) : from }));
    this.#sync();
    const now = read(this.project.text(file));
    const others = clashing(now, fields);
    if (others.length === 0) return this.#setValues(file, failure, fields);
    this.#ask(file, others, now, t("Keep mine"), () => void this.#setValues(file, failure, fields), what);
    return false;
  }

  #setValues(file: Valued, failure: string, fields: readonly Field[]): boolean {
    const values = changing(read(this.project.text(file)), fields);
    return values.length === 0 || this.#make(file, failure, () => this.project.setValues(file, values as Json));
  }

  /** Makes a change with controls that can be taken back. Whether it was made. */
  #make(file: string, failure: string, change: () => void): boolean {
    this.settle();
    this.#sync();
    const before = this.project.text(file) ?? "{}\n";
    const done = this.#do(failure, change);
    this.#reread([file]);
    const after = this.project.text(file);
    if (!done || after === null || after === before) return done;
    // The look is in two files, and one for whoever changes it.
    const place = file === "theme.json" || (file === "kuroko.json" && this.view() === "look") ? "look" : file;
    this.#keep({ file, place, before, after });
    return done;
  }

  /**
   * Writes a tag into the line at the caret. From elsewhere that is where the caret was in the script, as long as the line is
   * still there: the writer is brought back to it.
   */
  type(tag: string): void {
    if (this.#editing?.type !== undefined) return void (this.#editing.type(tag) || this.#noLine());
    this.settle();
    // The line may have changed on the disk a moment ago.
    this.#sync();
    const left = this.#left();
    const there = left === null || left.file !== this.scene() ? null : this.#placeOf(left);
    if (left === null || there === null || there.mark === null) return this.#noLine(left !== null);
    this.jump(() => this.toScript());
    this.#turnTo(left.file, there.at, true, there.mark);
    this.#onceThere(() => this.#editing?.type?.(tag) || this.#noLine());
  }

  /** Once the script is in view with the caret in its place, which takes it a few frames. */
  #onceThere(run: () => void, frames = 3): void {
    requestAnimationFrame(() => (frames === 0 ? run() : this.#onceThere(run, frames - 1)));
  }

  /** There is no line to write in; `gone` where there was one. */
  #noLine(gone = false): void {
    const writing = this.view() === "write";
    say({
      title: t("The caret is in no line"),
      detail: gone && !writing ? t("The line it was in is another one now. Press into the words where it is to be.") : t("Press into the words where it is to be, or drag it there."),
      ...(writing
        ? {}
        : {
            action: {
              label: t("Go to the script"),
              run: () => {
                this.toScript();
                this.#onceThere(() => this.toCaret());
              },
            },
          }),
    });
  }

  /** `editor` is the one in view. Returns what ends that. */
  inView(editor: Editing): () => void {
    this.#editing = editor;
    return () => {
      const caret = editor.caret();
      if (caret !== null) this.#carets.set(editor.file, caret);
      if (this.#editing === editor) this.#editing = null;
      if (editor.type === undefined) return;
      queueMicrotask(() => {
        // What was typed last is part of the line by then.
        this.buffer(editor.file)?.collect();
        this.#left.set(this.#spotIn(editor.file));
      });
    };
  }

  /** What can be done with what the caret is in. */
  commandsHere(): Commands {
    this.caret();
    return this.#editing?.commands?.() ?? [];
  }

  /** Where the caret is in a text, or was when that was in view last. */
  caretIn(file: string): { at: Position; mark: Mark | null } | null {
    return (this.#editing?.file === file ? this.#editing.caret() : null) ?? this.#carets.get(file) ?? null;
  }

  /** Calls `heard` with the files other programs changed, once they are taken in. */
  onDisk: (files: readonly string[]) => void = () => {};

  /** Takes in what other programs wrote, without waiting to be told of it. */
  readDisk(): { changed: readonly string[]; conflicts: readonly string[] } {
    // It says what changed, and so does not go through `#sync`.
    this.settle();
    const changes = this.project.sync() as unknown as Changes;
    if (changes.files.length > 0 || changes.conflicts.length > 0 || changes.listing) this.#take(changes);
    return { changed: changes.files, conflicts: this.#snapshot().conflicts };
  }

  #take(changes: Changes): void {
    if (this.#closed) return;
    this.#reread(changes.files.filter((file) => !changes.conflicts.includes(file)));
    this.comparing.news(changes.conflicts);
    this.#refresh();
    this.onDisk(changes.files);
  }

  #reread(files: readonly string[]): void {
    for (const file of files) {
      const buffer = this.#buffers.get(file);
      buffer?.collect();
      if (buffer === undefined || buffer.pending) continue;
      const text = this.project.text(file);
      if (text === null) {
        this.#buffers.delete(file);
        continue;
      }
      buffer.version = this.project.version(file) ?? buffer.version;
      buffer.write(text, "disk");
    }
  }

  /** Reads the panels' state again. */
  #refresh(): void {
    if (this.#closed) return;
    const snapshot = this.project.snapshot() as unknown as Snapshot;
    this.comparing.prune(snapshot.conflicts);
    batch(() => {
      takeDirectives(snapshot.directives);
      takeCalls(snapshot.calls);
      this.#snapshot.set(snapshot);
      this.#revision.update((revision) => revision + 1);
      const { scenes, characters } = snapshot;
      const pages = [...snapshot.lore, ...snapshot.glossary];
      if (!scenes.some((scene) => scene.file === this.scene())) this.scene.set(entryOf(scenes));
      if (!characters.some((character) => character.id === this.person())) this.person.set(characters[0]?.id ?? null);
      if (!pages.some((page) => page.file === this.page())) this.page.set(pages[0]?.file ?? null);
      const { collections } = snapshot;
      const open = collections.find(({ name }) => name === this.collection()) ?? collections[0];
      this.collection.set(open?.name ?? null);
      if (!open?.records.some(({ id }) => id === this.record())) this.record.set(open?.records[0]?.id ?? null);
    });
  }

  // Changes made with controls: they are saved as they are made

  #do(failure: string, change: () => void): boolean {
    this.settle();
    try {
      change();
    } catch (error) {
      complain(failure, error);
      return false;
    }
    this.#refresh();
    return true;
  }

  setCharacter(id: string, path: readonly string[], value: Json): void {
    this.#make(`characters/${id}.yaml`, t("The card was not changed"), () => this.project.setCharacter(id, [...path], value));
  }

  setManifest(path: readonly string[], value: Json): boolean {
    return this.setFields("kuroko.json", t("kuroko.json was not changed"), [{ path, to: value }]);
  }

  setTheme(path: readonly string[], value: Json): boolean {
    return this.setFields("theme.json", t("The theme was not changed"), [{ path, to: value }]);
  }

  /** What `theme.json` itself says at a place, whatever the look makes of it. */
  themeAt(path: readonly string[]): Json {
    return valueAt(read(this.project.text("theme.json")), path);
  }

  /** Makes `change`, unless somebody else has given the same value another one (`theirs`) while the writer was at it: then they are asked. */
  unlessChanged(what: string, mine: string, theirs: string | undefined, change: () => void): void {
    if (theirs === undefined) return change();
    this.question.set({
      title: t("Somebody else changed this too"),
      message: t("%{what} is %{theirs} now. Yours is %{mine}.", { what, theirs, mine }),
      action: t("Keep mine"),
      mine: change,
    });
  }

  addScene(title: string): void {
    this.#do(t("The scene was not made"), () => this.openScene(this.project.addScene(title)));
  }

  addCharacter(name: string, color: string): void {
    this.#do(t("The character was not made"), () => this.openPerson(this.project.addCharacter(name, color)));
  }

  /** Makes a movement and opens it; its name, or `null` where that failed. */
  addAnimation(title: string, who: string | null = null): string | null {
    let name: string | null = null;
    this.#do(t("The movement was not made"), () => {
      name = this.project.addAnimation(title);
    });
    if (name !== null) this.motion.open(name, who);
    return name;
  }

  /** Writes a movement into its file. Whether it could be. */
  setAnimation(name: string, keyframes: Keyframes): boolean {
    const done = this.#do(t("The movement was not changed"), () => this.project.setAnimation(name, keyframes as unknown as Json));
    this.#reread([`animations/${name}.yaml`]);
    return done;
  }

  addPage(title: string): void {
    this.#write(() => this.project.addPage(title));
  }

  /** Adds a word to the glossary, to be explained. */
  addEntry(title: string): void {
    this.#write(() => this.project.addEntry(title));
  }

  #write(add: () => string): void {
    this.#do(t("The page was not made"), () => {
      const id = add();
      this.open("notes");
      this.page.set(id);
      // Writing goes on below the title.
      const lines = (this.project.text(id) ?? "").split("\n");
      this.#turnTo(id, { line: lines.length - 1, column: lines.at(-1)!.length }, true);
    });
  }

  /** Takes texts of the writer's into the notes, and opens the last one. */
  importPages(files: readonly string[]): void {
    for (const from of files) {
      this.#do(t("The page was not taken in"), () => {
        this.open("notes");
        this.page.set(this.project.importPage(from));
      });
    }
  }

  /** Takes a file out of the game, with a way back. */
  remove(file: string, name: string): void {
    const text = this.project.text(file);
    const done = this.#do(t("%{name} was not removed", { name }), () => this.project.remove(file));
    if (!done) return;
    this.#buffers.delete(file);
    say({ title: t("%{name} was removed", { name }), detail: text === null ? undefined : t("A copy stays in .cache/recovered.") });
  }

  // Variables

  /** Every place that has to do with a variable. */
  usesOf(path: string): VariableUses {
    this.settle();
    return this.ask<VariableUses>((project) => project.variableUses(path));
  }

  /** Whether a condition holds at the line on the stage, with other values where `tried` has them; `null` where that cannot be told. */
  holds(condition: string, tried: { readonly [variable: string]: Json } = {}): boolean | null {
    const { variables, persistent_variables: kept } = this.#snapshot().manifest;
    const first = Object.fromEntries([
      ...Object.entries(variables).map(([name, { default: value }]) => [name, value]),
      ...Object.entries(kept).map(([name, { default: value }]) => [`persistent.${name}`, value]),
    ]);
    return this.ask<boolean | null>((project) => project.holds(condition, { ...first, ...this.values(), ...tried } as Json));
  }

  /** Declares a variable as `to`, and writes that name wherever it is clear that the variable is meant. Whether it could. */
  renameVariable(from: string, to: string, declared: Json): boolean {
    const left = this.takeIn<readonly VariableUse[]>(t("It was not renamed"), (project) => project.renameVariable(from, to, declared));
    if (left === null) return false;
    say({
      kind: "done",
      title: t("%{name} is called %{to} now", { name: from, to }),
      detail: left.length === 0 ? undefined : tn(left.length, "1 line still has the old name", "%{count} lines still have the old name"),
      action: { label: t("Take it back"), run: this.#backTo() },
    });
    return true;
  }

  /** Takes a variable out of what the story declares, with a way back. */
  removeVariable(path: string): boolean {
    const done = this.takeIn<true>(t("%{name} was not removed", { name: path }), (project) => {
      project.removeVariable(path);
      return true;
    });
    if (done === null) return false;
    say({ title: t("%{name} was removed", { name: path }), action: { label: t("Put it back"), run: this.#backTo() } });
    return true;
  }

  // The content of the game's own screens

  /** Every place that has to do with a record. */
  recordUses(collection: string, id: string): RecordUses {
    this.settle();
    return this.ask<RecordUses>((project) => project.recordUses(collection, id));
  }

  /**
   * Sets what a record says in one field, for every place that uses it; `null` takes it out. Where somebody else has given it
   * another value meanwhile, the writer is asked first. Whether it is set.
   */
  setRecord(collection: string, id: string, field: string, value: Json): boolean {
    const known = this.recordOf(collection, id);
    this.settle();
    this.#sync();
    const now = this.recordOf(collection, id);
    if (known === null || now === null) {
      say({ kind: "problem", title: t("It was not changed"), detail: t("The game has no %{id} anymore.", { id }) });
      return false;
    }
    const [was, theirs] = [known.values[field] ?? null, now.values[field] ?? null];
    const set = () => this.#changed(t("It was not changed"), [now.file], (project) => project.setRecord(collection, id, field, value));
    if (equal(was, theirs) || equal(theirs, value)) return equal(theirs, value) || set();
    const told = (value: Json) => (value === null ? t("nothing||no value") : typeof value === "string" ? value : JSON.stringify(value));
    this.unlessChanged(`${now.title} (${field})`, told(value), told(theirs), () => void set());
    return false;
  }

  /** Makes a record with these values. Whether it is there. */
  addRecord(collection: string, id: string, values: { [field: string]: Json }): boolean {
    return this.#changed(t("It was not made"), [], (project) => project.addRecord(collection, id, values));
  }

  /** Has the records of a collection come in this order. */
  arrangeRecords(collection: string, ids: readonly string[]): boolean {
    const files = this.collectionOf(collection)?.records.map(({ file }) => file) ?? [];
    return this.#changed(t("The order was not changed"), files, (project) => project.arrangeRecords(collection, [...ids]));
  }

  /** Gives a record another id, wherever it is named. Whether it could. */
  renameRecord(collection: string, id: string, to: string): boolean {
    this.readDisk();
    if (!this.#changed(t("It was not renamed"), null, (project) => project.renameRecord(collection, id, to))) return false;
    if (this.collection() === collection && this.recordOf(collection, to) !== null) this.record.set(to);
    say({ kind: "done", title: t("%{name} is called %{to} now", { name: id, to }), action: { label: t("Take it back"), run: this.#backTo() } });
    return true;
  }

  /** Takes a record out of the game, with a way back. */
  removeRecord(collection: string, id: string): boolean {
    const record = this.recordOf(collection, id);
    if (record === null) return false;
    const { title: name, file } = record;
    if (!this.#changed(t("%{name} was not removed", { name }), [file], (project) => project.removeRecord(collection, id))) return false;
    say({ title: t("%{name} was removed", { name }), action: { label: t("Put it back"), run: this.#backTo() } });
    return true;
  }

  /** Declares what a screen of the game can answer, the usual first. Whether it is. */
  setAnswers(target: string, answers: readonly Answer[]): boolean {
    return this.#changed(t("It was not changed"), null, (project) => project.setAnswers(target, answers as unknown as Json));
  }

  /** Changes files of the game in one step; `files` are those that are written, where that is known. Whether it could. */
  #changed(failure: string, files: readonly string[] | null, change: (project: StudioProject) => unknown): boolean {
    if (!this.#ready(files ?? undefined)) return false;
    const done = this.#whole<true>(failure, (project) => {
      change(project);
      return true;
    });
    return done === true;
  }

  // Languages and voices

  /** What `read` of the project says, as the game is now. */
  ask<T>(read: (project: StudioProject) => unknown): T {
    this.#revision();
    return read(this.project) as T;
  }

  /** Gives a text a translation. Whether it is kept. */
  translate(tag: string, key: string, text: string): boolean {
    return this.#do(t("The translation was not kept"), () => this.project.translate(tag, key, text));
  }

  /** The translation of a text is right, although the text is another one now. */
  confirmText(tag: string, key: string): void {
    this.#do(t("The translation was not kept"), () => this.project.confirmText(tag, key));
  }

  /** Gives every line an id for translations and voices to hold on to. */
  nameLines(): void {
    let files: string[] = [];
    this.#do(t("The lines got no ids"), () => {
      files = this.project.nameLines();
    });
    this.#reread(files);
  }

  /**
   * Changes the game's files as `change` does, and takes that in; what it did, or `null` where it failed. It is taken back
   * as a whole.
   */
  takeIn<T>(failure: string, change: (project: StudioProject) => unknown): T | null {
    // Files are written that the writer may have changed.
    return this.#ready() ? this.#whole<T>(failure, change) : null;
  }

  #whole<T>(failure: string, change: (project: StudioProject) => unknown): T | null {
    this.settle();
    this.#sync();
    let done: T | null = null;
    const made = this.#do(failure, () => {
      done = change(this.project) as T;
    });
    this.#reread([...this.#buffers.keys()]);
    this.#stepped();
    return made ? done : null;
  }

  /** Keeps what was just done to files, to be taken back. */
  #stepped(): void {
    const last = this.project.lastStep() as unknown as { step: number; files: string[] } | null;
    if (last === null) return;
    this.#keep({ ...last, place: this.#place(), written: this.#written() });
    this.onDisk(last.files);
  }

  /** Takes back the last thing that was done to files where the writer is, for the notice that tells of it. */
  #backTo(): () => void {
    const last = this.#done.at(-1);
    return () => {
      // It may have been taken back and done again meanwhile.
      const change = this.#done.find((change): change is Step => "step" in change && last !== undefined && "step" in last && change.step === last.step);
      if (change !== undefined) this.#turn(change, this.#done, this.#undone, false);
    };
  }

  /** What takes files in as assets of a kind. */
  #assetsOf(kind: AssetKind): Receiver {
    return {
      title: t(FILE_KINDS[kind as FileKind]?.title ?? "Pictures"),
      pictured: PICTURED.includes(kind),
      about: t("Everything that uses it gets the new one."),
      there: (wanted) => {
        const known = this.#snapshot().assets.find((asset) => asset.kind === kind && asset.key.toLowerCase() === wanted.toLowerCase());
        if (known === undefined) return null;
        const { key, file } = known;
        const count = Object.values(known.uses).reduce((sum, count) => sum + count, 0);
        return {
          key,
          version: this.project.assetVersion(kind, key),
          layers: PICTURED.includes(kind) ? [{ url: this.url(file) }] : [],
          uses: count === 0 ? t("Nothing uses it yet.") : tn(count, "It is used at 1 place.", "It is used at %{count} places."),
        };
      },
      take: (files) => {
        const placed = this.#whole<string[]>(t("The files were not taken in"), (project) => project.takeIn(kind, files as unknown as Json));
        if (placed === null) return null;
        this.library.brought(kind, files.map(({ key }) => key));
        this.#tell(files, placed);
        return placed.map((file, at) => ({ key: files[at]!.key, file }));
      },
    };
  }

  /** What takes pictures in as expressions of somebody in `dress`, or in the first of what they have. */
  #facesOf(id: string, dress: Dress): Receiver {
    const { outfits = [], poses = [] } = this.character(id) ?? {};
    const worn = [outfits.length > 1 && (dress.outfit ?? outfits[0]), poses.length > 1 && (dress.pose ?? poses[0])].filter((name) => typeof name === "string");
    /** They look like they do at first. */
    const first = (dress.outfit ?? outfits[0]) === outfits[0] && (dress.pose ?? poses[0]) === poses[0];
    return {
      title: this.character(id)?.name ?? id,
      pictured: true,
      about: worn.length > 0 ? t("Only for %{names}: the others keep theirs.", { names: listed(worn.map(spaced)) }) : t("They look like that everywhere from now on."),
      there: (wanted) => {
        const card = this.character(id);
        const key = naming(wanted, Object.keys(card?.expressions ?? {})).there;
        if (card === undefined || key === null) return null;
        const source = card.expressions[key];
        // One that waits for its picture gets it, and so does an outfit that had none of its own.
        if (key === wanted && layersOf(this, card, key, dress).length === 0 && source !== null) return null;
        if (key === wanted && !first && typeof source === "string" && !source.includes("{")) return null;
        const drawn = spriteOf(this, card, key, dress);
        return { key, version: (drawn?.layers ?? []).map((file) => `${file} ${this.url(file)}`).join(" "), layers: layersOf(this, card, key, dress) };
      },
      take: (files) => {
        const known = this.character(id)?.expressions ?? {};
        const pictures = files.map((file) => ({ key: file.key, from: file.from, over: file.over || file.key in known, layer: this.#faceLayer(id, file.key, dress) }));
        const done = this.#whole<null | undefined>(t("The picture was not imported"), (project) =>
          project.takeInExpressions(id, pictures as unknown as Json, dress.outfit ?? null, dress.pose ?? null),
        );
        if (done === null) return null;
        const placed = files.map(({ key }) => ({ key, file: spriteOf(this, this.character(id), key, dress)?.layers[0] ?? "" }));
        this.#tell(files, placed.map(({ file }) => file));
        return placed;
      },
    };
  }

  /** Says which files are in the game now, and how to get back what they are in place of. */
  #tell(files: readonly Taken[], placed: readonly string[]): void {
    const over = files.filter((file) => file.over).length;
    say({
      kind: "done",
      title: over > 0 && files.length === 1 ? t("%{name} was replaced", { name: files[0]!.key }) : tn(files.length, "Imported", "%{count} files are in the game"),
      detail: placed.join("\n"),
      ...(over > 0 ? { action: { label: over === 1 ? t("Put the old one back") : t("Put the old ones back"), run: this.#backTo() } } : {}),
    });
  }

  /** Takes files in as assets that are called like them. Where a name is taken the writer is asked. What came of them. */
  bring(kind: AssetKind, files: readonly string[]): Promise<Placed[]> {
    return this.arriving.bring(this.#assetsOf(kind), files);
  }

  /** Makes a file the asset `key`, for everything that uses it. Asks first, unless it has none yet. */
  replaceAsset(kind: AssetKind, key: string, from: string): Promise<Placed[]> {
    return this.arriving.replace(this.#assetsOf(kind), key, from);
  }

  /** The same for one that was compared with what is there, which was `was`: it is asked for only where that is another one by now. */
  replaceSeen(kind: AssetKind, key: string, from: string, was: string | null): Promise<Placed[]> {
    return this.arriving.replaceSeen(this.#assetsOf(kind), key, from, was);
  }

  /** What the game has by this name. */
  thereOf(kind: AssetKind, key: string): There | null {
    return this.#assetsOf(kind).there(key);
  }

  /** The same for the expressions of somebody. */
  bringFaces(id: string, files: readonly string[], dress: Dress = {}): Promise<Placed[]> {
    return this.arriving.bring(this.#facesOf(id, dress), files);
  }

  replaceFace(id: string, key: string, from: string, dress: Dress = {}): Promise<Placed[]> {
    return this.arriving.replace(this.#facesOf(id, dress), key, from);
  }

  /** Gives somebody an expression that is still to be drawn. Whether they have it. */
  addExpression(id: string, key: string, placeholder: string): boolean {
    return this.#make(`characters/${id}.yaml`, t("The expression was not added"), () => this.project.addExpression(id, key, placeholder));
  }

  /** Takes the files of assets out of the game, with a way back. Whether they are gone. */
  removeAssets(assets: readonly { kind: string; key: string }[], called?: string): boolean {
    const name = called ?? (assets.length === 1 ? spaced(assets[0]!.key) : t("What was chosen"));
    const all = assets.map(({ kind, key }) => ({ kind, key }));
    const done = this.#whole<true>(t("%{name} was not removed", { name }), (project) => {
      project.removeAssets(all);
      return true;
    });
    if (done === null) return false;
    say({
      title: assets.length === 1 || called !== undefined ? t("%{name} was removed", { name }) : tn(assets.length, "%{count} file was removed", "%{count} files were removed"),
      action: { label: assets.length === 1 ? t("Put it back") : t("Put them back"), run: this.#backTo() },
    });
    return true;
  }

  /** Gives an asset another name, wherever the game has its name. Whether it could. */
  renameAsset(kind: AssetKind, key: string, to: string): boolean {
    // Somebody else may have named it somewhere while the writer thought of a name.
    this.readDisk();
    const { places } = this.project.assetUses(kind, key) as unknown as AssetUses;
    // Only what is written to is saved: anything else the writer began stays open.
    const files = new Set(places.flatMap(({ by, file }) => (by === "word" && file !== null ? [file] : [])));
    if (!this.#ready(files)) return false;
    const done = this.#whole<true>(t("It was not renamed"), (project) => {
      project.renameAsset(kind, key, to);
      return true;
    });
    if (done === null) return false;
    this.library.renamed(kind, key, to);
    say({
      kind: "done",
      title: t("%{name} is called %{to} now", { name: spaced(key), to: spaced(to) }),
      detail: files.size === 0 ? undefined : tn(files.size, "Changed in 1 file", "Changed in %{count} files"),
      action: { label: t("Take it back"), run: this.#backTo() },
    });
    return true;
  }

  /**
   * The layer a picture for an expression belongs to: the only one with a picture for each, of somebody whose
   * expressions are drawn with layers.
   */
  #faceLayer(id: string, expression: string, dress: Dress): number | null {
    const card = this.character(id);
    if (card?.layers === undefined || (card.expressions[expression] ?? null) !== null) return null;
    const layers = card.layers.map(opened);
    const faces = layers.flatMap((layer, at) => (varies(layer, "expression") && shows(layer, { expression, ...dress }) ? [at] : []));
    return faces.length === 1 ? faces[0]! : null;
  }

  /** Has an expression drawn with the layers of the card. */
  stack(id: string, expression: string): void {
    this.#do(t("The card was not changed"), () => this.project.stackExpression(id, expression));
    this.#reread([`characters/${id}.yaml`]);
  }

  /** Calls an expression, an outfit or a pose something else, and its files too. Whether it could. */
  rename(id: string, what: Naming, from: string, to: string): boolean {
    const done = this.takeIn<true>(t("It was not renamed"), (project) => {
      project.renameLook(id, what, from, to);
      return true;
    });
    this.#reread([`characters/${id}.yaml`]);
    return done === true;
  }

  // The story map

  /** Every part of the story and how they connect, as the script is now. The scenes in the files `folded` are one card each. */
  flow(folded: readonly string[] = []): Flow {
    this.#revision();
    this.#arranged();
    return this.project.flow([...folded]) as unknown as Flow;
  }

  /** Keeps where parts of the map were put: `moved` of `flow`, changed. */
  arrange(moved: Flow["moved"]): void {
    try {
      this.project.arrange(moved as unknown as Json);
    } catch (error) {
      complain(t("The arrangement was not kept"), error);
    }
    this.#arranged.update((times) => times + 1);
  }

  // Getting around

  /** The caret is somewhere else. */
  look(file: string, at: Position): void {
    const now = this.caret();
    if (now?.file === file && now.at.line === at.line && now.at.column === at.column) return;
    this.caret.set({ file, at });
  }

  /** Gives the keyboard to the details of what the caret is in. */
  toDetails(): void {
    focusNext();
    this.detailed.update((times) => times + 1);
  }

  /** Gives the keyboard back to the script, where the caret was. */
  toCaret(): void {
    const caret = this.caret();
    if (caret !== null) this.#turnTo(caret.file, caret.at, true);
  }

  /** Where the writer is now. */
  here(): Place {
    const [scene, page] = [this.scene(), this.page()];
    return {
      view: this.view(),
      section: this.section(),
      lookPart: this.lookPart(),
      tongue: this.tongue(),
      drawer: this.drawer(),
      mode: this.mode(),
      scene,
      person: this.person(),
      collection: this.collection(),
      record: this.record(),
      page,
      spot: scene === null ? null : this.#spotIn(scene),
      leaf: page === null ? null : this.#spotIn(page),
    };
  }

  #spotIn(file: string): Spot | null {
    const caret = this.caret();
    const known = this.caretIn(file);
    // The editor of a scene that is not in view knows only what was there when it was left.
    const at = caret?.file === file ? caret.at : known?.at;
    const text = this.buffer(file)?.text();
    if (at === undefined || text === undefined) return null;
    return spotAt(file, text, at, this.#partsOf(file), known?.at.line === at.line ? known.mark : null);
  }

  #partsOf(file: string): readonly { id: string; line: number }[] {
    return this.#snapshot().scenes.find((scene) => scene.file === file)?.labels ?? [];
  }

  /** The place of a spot by now; `null` where its file is gone. */
  #placeOf(spot: Spot): { at: Position; mark: Mark | null } | null {
    const text = this.buffer(spot.file)?.text();
    return text === undefined ? null : found(spot, text, this.#partsOf(spot.file));
  }

  /** Opens what of a place there still is. */
  #open(place: Partial<Place>): void {
    const { scenes, characters, lore, glossary } = this.#snapshot();
    const { view, section, lookPart, tongue, drawer, mode, scene, person, page, collection, record } = place;
    batch(() => {
      if (VIEWS.includes(view!)) this.view.set(view!);
      if (SECTIONS.includes(section!)) this.section.set(section!);
      if (LOOKS.includes(lookPart!)) this.lookPart.set(lookPart!);
      if (tongue !== undefined) this.tongue.set(tongue);
      if (DRAWERS.includes(drawer!)) this.drawer.set(drawer!);
      if (mode === "visual" || mode === "source") this.mode.set(mode);
      if (scenes.some(({ file }) => file === scene)) this.scene.set(scene!);
      if (characters.some(({ id }) => id === person)) this.person.set(person!);
      if ([...lore, ...glossary].some(({ file }) => file === page)) this.page.set(page!);
      if (this.collectionOf(collection ?? "") !== null) {
        this.collection.set(collection!);
        this.record.set((this.recordOf(collection!, record ?? "") ?? this.collectionOf(collection!)!.records[0])?.id ?? null);
      }
    });
  }

  /** Goes on where the writer was when the game was closed. Nothing is written or played for it. */
  #takeUp(place: Partial<Place>): void {
    this.#open(place);
    this.#left.set(place.spot ?? null);
    for (const spot of [place.leaf, place.spot]) {
      const there = spot && this.#placeOf(spot);
      if (!spot || !there) continue;
      this.#carets.set(spot.file, there);
      if (spot.file === this.scene()) this.caret.set({ file: spot.file, at: there.at });
    }
  }

  /**
   * Goes somewhere else in the game: the writer can come back to where they were. Where they were is where the caret is in
   * that moment. `passing` is for what the arrow keys lead through as well.
   */
  jump(go: () => void, passing = false): void {
    if (this.#jumping) return go();
    untracked(() => {
      const from = this.here();
      const visit = this.#visit()?.id;
      this.#jumping = true;
      try {
        batch(go);
      } finally {
        this.#jumping = false;
      }
      const to = this.#visit();
      const elsewhere = to !== null && to.id !== visit && to.file === from.scene && from.view === "write" && to.at.line !== from.spot?.line;
      if (!elsewhere && same(from, this.here())) return;
      const quick = passing && Date.now() - this.#passed < PASSING_MS;
      this.#passed = passing ? Date.now() : 0;
      if (!quick) this.#trail.set(left(this.#trail(), from));
    });
  }

  /** Whether there is a place to go back to, or `forth` to. */
  canTurn(forth: boolean): boolean {
    const { back, ahead } = this.#trail();
    return (forth ? ahead : back).length > 0;
  }

  /** Goes back to where the writer was before the last jump, or `forth` again. */
  turnBack(forth: boolean): void {
    this.settle();
    const { scenes, characters, lore, glossary } = this.#snapshot();
    // A list that had nothing in it is a place as well.
    const there = ({ view, section, scene, person, page, collection, record }: Place) => {
      if (view === "write") return scene === null || scenes.some(({ file }) => file === scene);
      if (view !== "bible") return true;
      if (section === "cast") return person === null || characters.some(({ id }) => id === person);
      if (section === "records") return collection !== null && (record === null || this.recordOf(collection, record) !== null);
      return section !== "notes" || page === null || [...lore, ...glossary].some(({ file }) => file === page);
    };
    const next = turned(this.#trail(), forth, this.here(), there);
    if (next === null) return this.#trail.update(({ back, ahead }) => (forth ? { back, ahead: [] } : { back: [], ahead }));
    const { to } = next;
    batch(() => {
      this.#trail.set(next.trail);
      this.#open(to);
      const spot = to.view === "write" ? to.spot : to.view === "bible" && to.section === "notes" ? to.leaf : null;
      const now = spot && this.#placeOf(spot);
      if (spot && now) this.#turnTo(spot.file, now.at, true, now.mark);
      else queueMicrotask(() => this.arrived());
    });
  }

  /** Opens one of the workspaces. */
  turnTo(view: View): void {
    this.jump(() => this.view.set(view), true);
  }

  /** Opens a part of the Bible. */
  open(section: Section): void {
    this.jump(() => {
      this.view.set("bible");
      this.section.set(section);
    });
  }

  /** Opens a part of the look. */
  openLook(part: LookPart, passing = false): void {
    this.jump(() => {
      this.lookPart.set(part);
      this.view.set("look");
    }, passing);
  }

  /** Brings the script to the writer. */
  toScript(): void {
    this.jump(() => this.view.set("write"));
  }

  /** Opens somebody's card. */
  openPerson(id: string): void {
    this.jump(() => {
      this.person.set(id);
      this.open("cast");
    });
  }

  /** Opens a page of the notes. */
  openPage(file: string): void {
    this.jump(() => {
      this.page.set(file);
      this.open("notes");
    });
  }

  /** Opens a record, or a collection where it was left. */
  openRecord(collection: string, id: string | null = null): void {
    this.jump(() => {
      const records = this.collectionOf(collection)?.records ?? [];
      if (id !== null || this.collection() !== collection) this.record.set(id ?? records[0]?.id ?? null);
      this.collection.set(collection);
      this.open("records");
    });
  }

  /**
   * Where the caret is in the script, or was when that was left: at the same words, whatever was written since. `null` where
   * they are gone.
   */
  scriptCaret(): Caret | null {
    if (this.#editing?.type !== undefined) return this.caret();
    const spot = this.#left();
    const there = spot === null || spot.file !== this.scene() ? null : this.#placeOf(spot);
    return spot === null || there === null || there.mark === null ? null : { file: spot.file, at: there.at };
  }

  /**
   * Brings the writer back to the script, with the caret in this place, and does something there once the editor is in view:
   * it can take that back.
   */
  toPlace({ file, at }: Caret, then: () => void = () => {}): void {
    if (this.#editing?.type !== undefined && this.scene() === file) return then();
    this.jump(() => {
      this.openScene(file);
      this.#turnTo(file, at, true);
    });
    this.#onceThere(then);
  }

  /** Opens a language. */
  openTongue(tongue: Tongue): void {
    this.jump(() => {
      this.tongue.set(tongue);
      this.open("languages");
    });
  }

  openScene(file: string): void {
    this.jump(() => {
      this.scene.set(file);
      this.toScript();
    });
  }

  /** Shows a place, whatever kind of file it is in. */
  go(file: string, at: Position = { line: 0, column: 0 }): void {
    const tag = /^locales\/(.+)\.json$/.exec(file)?.[1];
    if (tag !== undefined) return this.openTongue({ part: "texts", tag });
    if (file === "directives.yaml") {
      say({ title: t("The game's own directives are edited outside Studio"), detail: t("%{file}, line %{line}", { file, line: at.line + 1 }) });
      return;
    }
    const { characters, lore, glossary, problems, animations, collections } = this.#snapshot();
    const holder = collections.find(({ records }) => records.some((record) => record.file === file));
    if (holder !== undefined) return this.openRecord(holder.name, holder.records.find((record) => record.file === file)!.id);
    const movement = /^animations\/(.+)\.yaml$/.exec(file)?.[1];
    if (movement !== undefined && movement in animations) return this.motion.open(movement);
    if (/^(animations|assets|data|ui)\//.test(file)) {
      say({ title: t("This file is edited outside Studio"), detail: t("%{file}, line %{line}", { file, line: at.line + 1 }) });
      return;
    }
    const unread = problems.find((problem) => problem.file === file);
    if (/^(scenes|characters|world|glossary)\//.test(file) && unread && this.project.text(file) === null) {
      say({ title: t("%{file} cannot be shown", { file }), detail: `${unread.message}: ${unread.help ?? "read the file again later"}.` });
      return;
    }
    const character = characters.find((character) => character.file === file);
    const page = [...lore, ...glossary].find((page) => page.file === file);
    this.jump(() => {
      if (character) {
        this.openPerson(character.id);
      } else if (page) {
        this.openPage(page.file);
      } else if (file.endsWith(".scene.md")) {
        this.openScene(file);
      } else if (file === "theme.json") {
        this.turnTo("look");
      } else {
        this.open("variables");
      }
      this.#turnTo(file, at, true);
    });
  }

  /** Opens a line of a scene for somebody else than the writer. The keyboard stays where it is. */
  lead(file: string, at: Position): void {
    this.jump(() => {
      this.toScript();
      this.follow(file, at);
      this.look(file, at);
    });
  }

  /** Follows the rehearsal to a line. The keyboard stays where it is. */
  follow(file: string, at: Position): void {
    batch(() => {
      this.scene.set(file);
      this.#turnTo(file, at, false);
    });
  }

  #turnTo(file: string, at: Position, focus: boolean, mark: Mark | null = null): void {
    this.#visit.set({ id: (this.#visit()?.id ?? 0) + 1, file, at, focus, mark });
  }

  search(query: string): Found[] {
    this.settle();
    return this.project.search(query) as unknown as Found[];
  }

  close(): void {
    this.save();
    this.memory.write();
    this.#closed = true;
    clearTimeout(this.#rest);
    this.comparing.hush();
    this.listener.close();
    this.project.close();
  }
}
