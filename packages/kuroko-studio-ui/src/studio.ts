import { type Accessor, batch, computed, type Signal, signal } from "nsh";
import { StudioProject } from "kuroko/studio";

import { Buffer, type Origin } from "./buffer";
import type { AssetKind, Changes, CharacterCard, Flow, Found, Json, Position, Saved, SceneInfo, Snapshot } from "./native/types";
import { complain, say } from "./ui";

export type WorkspaceName = "world" | "board" | "script" | "look";
export type ScriptMode = "visual" | "source";

/** A place in a file to look at. `id` tells two visits of one place apart. */
export interface Visit {
  id: number;
  file: string;
  at: Position;
  /** The keyboard goes there too. */
  focus: boolean;
}

/** A caret in a scene. */
export interface Caret {
  file: string;
  at: Position;
}

/** How long the writer rests before the game is read again. */
const REST_MS = 200;

/**
 * One open game. The truth is on disk; what is not saved yet is in a `Buffer` per file, which the project is told of
 * once the writer rests. Everything the panels show comes from `snapshot`.
 */
export class Studio {
  readonly project: StudioProject;
  readonly #snapshot: Signal<Snapshot>;
  readonly #revision = signal(0);
  readonly #buffers = new Map<string, Buffer>();
  /** Counts how often parts of the storyboard were moved. */
  readonly #arranged = signal(0);
  readonly #visit = signal<Visit | null>(null);
  #rest: number | undefined;
  #closed = false;

  // Where the writer is

  readonly workspace = signal<WorkspaceName>("script");
  readonly mode = signal<ScriptMode>("visual");
  readonly scene: Signal<string | null>;
  readonly caret = signal<Caret | null>(null);
  /** What the world workspace shows: a character's id, a page's file, or the variables. */
  readonly topic = signal<{ kind: "character" | "page"; id: string } | { kind: "variables" }>({ kind: "variables" });

  constructor(project: StudioProject) {
    this.project = project;
    const snapshot = project.snapshot() as unknown as Snapshot;
    this.#snapshot = signal(snapshot);
    const { scenes, characters } = snapshot;
    this.scene = signal((scenes.find((scene) => scene.entry) ?? scenes[0])?.file ?? null);
    if (characters[0]) this.topic.set({ kind: "character", id: characters[0].id });
    const restored = project.restored();
    if (restored.length > 0) {
      say({ title: "Unsaved edits are back", detail: `Studio ended before they were saved: ${restored.join(", ")}` });
    }
    void project
      .follow((changes) => this.#take(changes as unknown as Changes))
      .catch((error: unknown) => complain("Changes made by other programs are not noticed", error));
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

  /** The scene that is open. */
  sceneInfo(): SceneInfo | null {
    const file = this.scene();
    return this.#snapshot().scenes.find((scene) => scene.file === file) ?? null;
  }

  character(id: string): CharacterCard | undefined {
    return this.#snapshot().characters.find((character) => character.id === id);
  }

  /** Where to load a file of the game from. */
  url(file: string): string {
    const { folder: root, copies } = this.#snapshot();
    // NSH keeps a picture by its file, whatever is there now: one that was replaced has a copy.
    const path = `${root}/${copies[file] ?? file}`.split("/").map((part, index) => (index === 0 ? part : encodeURIComponent(part)));
    return `file://${root.startsWith("/") ? "" : "/"}${path.join("/")}`;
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

  /** Tells the project what was written since. */
  settle(): void {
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
        complain(`${buffer.file} was not changed`, error);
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
    for (const error of errors) complain("Not saved", error);
    this.#refresh();
    return conflicts.length === 0 && errors.length === 0;
  }

  /** Settles a file that another program changed too. */
  resolve(file: string, mine: boolean): void {
    this.settle();
    this.#do(`${file} was not settled`, () => this.project.resolve(file, mine));
    this.#reread([file]);
  }

  /**
   * What the window's keys do, by keystroke. The visual editor takes every key while it has the focus, and hands
   * these on.
   */
  shortcuts: { readonly [keystroke: string]: () => void } = {};

  /** Calls `heard` with the files other programs changed, once they are taken in. */
  onDisk: (files: readonly string[]) => void = () => {};

  /** Takes in what other programs wrote, without waiting to be told of it. */
  readDisk(): { changed: readonly string[]; conflicts: readonly string[] } {
    this.settle();
    const changes = this.project.sync() as unknown as Changes;
    if (changes.files.length > 0 || changes.conflicts.length > 0 || changes.listing) this.#take(changes);
    return { changed: changes.files, conflicts: this.#snapshot().conflicts };
  }

  #take(changes: Changes): void {
    if (this.#closed) return;
    this.#reread(changes.files.filter((file) => !changes.conflicts.includes(file)));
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
    batch(() => {
      this.#snapshot.set(snapshot);
      this.#revision.update((revision) => revision + 1);
      const { scenes } = snapshot;
      if (!scenes.some((scene) => scene.file === this.scene())) this.scene.set(scenes[0]?.file ?? null);
      const topic = this.topic();
      const gone =
        (topic.kind === "character" && !snapshot.characters.some((character) => character.id === topic.id)) ||
        (topic.kind === "page" && !snapshot.lore.some((page) => page.file === topic.id));
      if (gone) {
        const first = snapshot.characters[0];
        this.topic.set(first ? { kind: "character", id: first.id } : { kind: "variables" });
      }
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
    this.#do("The card was not changed", () => this.project.setCharacter(id, [...path], value));
    this.#reread([`characters/${id}.yaml`]);
  }

  setManifest(path: readonly string[], value: Json): boolean {
    const done = this.#do("kuroko.json was not changed", () => this.project.setManifest([...path], value));
    this.#reread(["kuroko.json"]);
    return done;
  }

  setTheme(path: readonly string[], value: Json): void {
    this.#do("The theme was not changed", () => this.project.setTheme([...path], value));
    this.#reread(["theme.json"]);
  }

  addScene(title: string): void {
    this.#do("The scene was not made", () => this.openScene(this.project.addScene(title)));
  }

  addCharacter(name: string, color: string): void {
    this.#do("The character was not made", () => {
      const id = this.project.addCharacter(name, color);
      this.workspace.set("world");
      this.topic.set({ kind: "character", id });
    });
  }

  addPage(title: string): void {
    this.#do("The page was not made", () => {
      const id = this.project.addPage(title);
      this.workspace.set("world");
      this.topic.set({ kind: "page", id });
      // Writing goes on below the title.
      const lines = (this.project.text(id) ?? "").split("\n");
      this.#turnTo(id, { line: lines.length - 1, column: lines.at(-1)!.length }, true);
    });
  }

  /** Takes a file out of the game, with a way back. */
  remove(file: string, name: string): void {
    const text = this.project.text(file);
    const done = this.#do(`${name} was not removed`, () => this.project.remove(file));
    if (!done) return;
    this.#buffers.delete(file);
    say({ title: `${name} was removed`, detail: text === null ? undefined : "A copy stays in .cache/recovered." });
  }

  /** Copies a file into the game as the asset `key`; its place there. */
  importAsset(kind: AssetKind, key: string | null, from: string): string | null {
    let file: string | null = null;
    const { assets } = this.#snapshot();
    this.#do("The file was not imported", () => {
      file = this.project.importAsset(kind, key, from);
    });
    if (file === null) return null;
    say({ kind: "done", title: "Imported", detail: file });
    if (assets.some((asset) => asset.file === file)) this.onDisk([file]);
    return file;
  }

  importExpression(id: string, expression: string, from: string): void {
    this.#do("The picture was not imported", () => this.project.importExpression(id, expression, from));
    this.#reread([`characters/${id}.yaml`]);
  }

  // The storyboard

  /** Every part of the story and how they connect, as the script is now. */
  flow(): Flow {
    this.#revision();
    this.#arranged();
    return this.project.flow() as unknown as Flow;
  }

  /** Keeps where parts of the storyboard were put: `moved` of `flow`, changed. */
  arrange(moved: Flow["moved"]): void {
    try {
      this.project.arrange(moved as unknown as Json);
    } catch (error) {
      complain("The arrangement was not kept", error);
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

  openScene(file: string): void {
    batch(() => {
      this.scene.set(file);
      this.workspace.set("script");
    });
  }

  /** Shows a place, whatever kind of file it is in. */
  go(file: string, at: Position = { line: 0, column: 0 }): void {
    if (file.startsWith("locales/")) {
      say({ title: "Translations are edited outside Studio", detail: `${file}, line ${at.line + 1}` });
      return;
    }
    const { characters, lore, problems } = this.#snapshot();
    const unread = problems.find((problem) => problem.file === file);
    if (/^(scenes|characters|world)\//.test(file) && unread && this.project.text(file) === null) {
      say({ title: `${file} cannot be shown`, detail: `${unread.message}: ${unread.help ?? "read the file again later"}.` });
      return;
    }
    const character = characters.find((character) => character.file === file);
    const page = lore.find((page) => page.file === file);
    batch(() => {
      if (character) {
        this.topic.set({ kind: "character", id: character.id });
        this.workspace.set("world");
      } else if (page) {
        this.topic.set({ kind: "page", id: page.file });
        this.workspace.set("world");
      } else if (file.endsWith(".scene.md")) {
        this.openScene(file);
      } else if (file === "theme.json") {
        this.workspace.set("look");
      } else {
        this.topic.set({ kind: "variables" });
        this.workspace.set("world");
      }
      this.#turnTo(file, at, true);
    });
  }

  /** Opens a line of a scene for somebody else than the writer. The keyboard stays where it is. */
  lead(file: string, at: Position): void {
    batch(() => {
      this.workspace.set("script");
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

  #turnTo(file: string, at: Position, focus: boolean): void {
    this.#visit.set({ id: (this.#visit()?.id ?? 0) + 1, file, at, focus });
  }

  search(query: string): Found[] {
    this.settle();
    return this.project.search(query) as unknown as Found[];
  }

  close(): void {
    this.save();
    this.#closed = true;
    clearTimeout(this.#rest);
    this.project.close();
  }
}
