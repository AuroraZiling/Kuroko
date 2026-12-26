// What is gone through in a language: its texts or its recordings, one of them at a time. The list of them and the form
// beside it look at the same one.

import { type Accessor, cleanup, computed, effect, keymap, type Signal, signal, untracked } from "nsh";
import type { DataTableRef } from "nsh/base";
import { follow } from "kuroko-player-ui";

import type { GameLanguage, Json, TextRow, VoiceLine, VoiceSheet } from "../native/types";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { focusNext, keepTyped } from "../ui";
import { t } from "../words";
import { languageOf, reviewed } from "./tongues";

export type Filter = "all" | "todo" | "changed" | "wrong";

/** Whether a text is one of those that `filter` is for. */
export const belongs = ({ state, problems = [] }: TextRow, filter: Filter): boolean =>
  filter === "all" || (filter === "todo" ? state === "missing" : filter === "changed" ? state === "outdated" : problems.length > 0);

/** The narrator's place among the characters. */
export const NARRATOR = "";

/** The words of the stage that were pressed and are not in the list. */
export interface Astray {
  /** What the text is known by; `null` for one without an id. */
  key: string | null;
}

/** A list that is gone through. */
export interface Queue {
  /** Where the chosen one is in it; `null` for none. */
  at: Accessor<number | null>;
  /** How many there are. */
  count: Accessor<number>;
  /** Where the chosen one is said, if it is said anywhere. */
  place: Accessor<{ file?: string; line?: number } | null>;
  /** On to one after it, or before. */
  step(by: number): void;
}

/** The texts of a translation. The search, the filter and the one that is open stay while another language is looked at. */
export class Texts implements Queue {
  readonly filter = signal<Filter>("all");
  readonly query = signal("");
  readonly astray = signal<Astray | null>(null);
  readonly rows: Accessor<TextRow[]>;
  readonly shown: Accessor<TextRow[]>;
  table: DataTableRef | null = null;
  readonly #studio: Studio;
  readonly #chosen = signal<string | null>(null);
  /** How often a text was opened to be written: each time its field is a new one, which takes the keyboard. */
  readonly opened = signal(0);
  /** What was typed and could not be kept, by language and key, until its field is there again. */
  readonly #typed = signal<{ readonly [text: string]: string }>({});
  /** What stays in the list although it no longer belongs there: what was just written. */
  readonly #kept = signal<string | null>(null);

  constructor(studio: Studio, rehearsal: Rehearsal) {
    this.#studio = studio;
    remembered(studio, "texts", { filter: this.filter, query: this.query, chosen: this.#chosen });
    // What was open stays in the list, also where it was translated since.
    this.#kept.set(this.#chosen());
    const here = () => reviewed(studio) === "texts";
    this.rows = computed(() => (here() ? studio.ask<TextRow[]>((project) => project.texts(studio.tongue().tag)) : []));
    this.shown = computed(() => this.rows().filter((row) => (belongs(row, this.filter()) || row.key === this.#kept()) && this.matches(row)));
    follow(this.filter, () => this.#kept.set(null));
    // Who was led to one of them has it open, whatever was looked for before.
    let led = 0;
    effect(() => {
      const sought = studio.library.sought();
      const tag = studio.tongue().tag;
      if (sought === null || sought.at === led || !sought.id.startsWith(`${tag}/`) || !here()) return;
      led = sought.at;
      queueMicrotask(() => untracked(() => this.reveal(sought.id.slice(tag.length + 1))));
    });
    // Another line is another question.
    follow(rehearsal.beat, () => this.astray.set(null));
    effect(() => {
      if (here()) cleanup(rehearsal.lend({ does: () => t("Translate this line"), press: (key) => this.find(key) }));
    });
  }

  readonly at = (): number | null => {
    const index = this.shown().findIndex(({ key }) => key === this.#chosen());
    return index < 0 ? null : index;
  };
  readonly count = (): number => this.shown().length;
  /** The one that is open. */
  readonly row = (): TextRow | null => {
    const at = this.at();
    return at === null ? null : this.shown()[at]!;
  };
  readonly place = this.row;

  matches({ source, text, speaker = "", key }: TextRow): boolean {
    const wanted = this.query().trim().toLowerCase();
    return wanted === "" || [source, text, speaker, key].some((words) => words.toLowerCase().includes(wanted));
  }

  choose(index: number, from: "list" | "stage" = "list"): void {
    const next = this.shown()[index];
    if (next === undefined) return;
    // What could not be kept stays where it is typed, until it can be.
    if (next.key !== this.#chosen() && !keepTyped()) {
      const at = this.at();
      if (at !== null) this.table?.select({ row: at });
      return;
    }
    this.astray.set(null);
    this.#kept.set(next.key);
    this.#chosen.set(next.key);
    // The stage shows where it is said.
    if (from === "list" && next.file !== undefined && next.line !== undefined) show(this.#studio, next.file, next.line);
  }

  /** Keeps what was typed for a text. Whether it could. */
  keep(tag: string, key: string, text: string): boolean {
    const kept = this.#studio.translate(tag, key, text);
    this.#typed.update(({ [`${tag}/${key}`]: _, ...others }) => (kept ? others : { ...others, [`${tag}/${key}`]: text }));
    return kept;
  }

  /** Whether something typed in a language waits for its field. */
  waits(tag: string): boolean {
    return Object.keys(this.#typed()).some((text) => text.startsWith(`${tag}/`));
  }

  /** What was typed for a text and could not be kept. It is the field's from here on. */
  takeTyped(tag: string, key: string): string | undefined {
    const { [`${tag}/${key}`]: typed, ...others } = untracked(this.#typed);
    if (typed !== undefined) this.#typed.set(others);
    return typed;
  }

  /** Writes the text of a row, wherever the keyboard was. */
  open(index: number, from: "list" | "stage" = "list"): void {
    focusNext();
    this.opened.update((times) => times + 1);
    this.choose(index, from);
  }

  step(by: number): void {
    if (!keepTyped()) return;
    const next = Math.max(0, Math.min(this.count() - 1, (this.at() ?? -1) + by));
    focusNext();
    this.choose(next);
    this.table?.select({ row: next });
  }

  /** Opens the text the stage says. What the list leaves out stays left out, and is only told of. */
  find(key: string | null): void {
    const index = this.shown().findIndex((row) => row.key === key);
    if (index < 0) {
      this.#chosen.set(null);
      return this.astray.set({ key });
    }
    this.open(index, "stage");
    this.table?.select({ row: index });
  }

  /** Shows a text that the list left out, whatever is looked for there. */
  reveal(key: string | null): void {
    this.filter.set("all");
    this.query.set("");
    this.find(key);
  }
}

/** What is to be recorded in a language, by who says it, and what was. */
export class Recordings implements Queue {
  readonly missing = signal(false);
  readonly query = signal("");
  /** Who is recorded. */
  readonly speaker = signal<string | null>(null);
  readonly sheets: Accessor<VoiceSheet[]>;
  readonly lines: Accessor<VoiceLine[]>;
  table: DataTableRef | null = null;
  readonly #studio: Studio;
  readonly #chosen = signal<string | null>(null);

  constructor(studio: Studio) {
    this.#studio = studio;
    remembered(studio, "voices", { missing: this.missing, query: this.query, speaker: this.speaker, chosen: this.#chosen });
    this.sheets = computed(() => {
      if (reviewed(studio) !== "voices") return [];
      const all = studio.ask<VoiceSheet[]>((project) => project.voices(this.language()));
      return all.filter(({ speaker, lines }) => speaker !== null || lines.some(({ wanted }) => wanted));
    });
    this.lines = computed(() => (this.sheet()?.lines ?? []).filter((line) => line.text !== "" && !(this.missing() && line.clip !== undefined) && this.#matches(line)));
  }

  /** The language, as the project knows it: `null` is that of the scripts. */
  language(): string | null {
    const { tag } = this.#studio.tongue();
    return languageOf(this.#studio, tag)?.own ? null : tag;
  }

  readonly sheet = (): VoiceSheet | null => this.sheets().find(({ speaker }) => (speaker ?? NARRATOR) === this.speaker()) ?? this.sheets()[0] ?? null;
  readonly at = (): number | null => {
    const index = this.lines().findIndex((line) => keyOf(line) === this.#chosen());
    return index < 0 ? null : index;
  };
  readonly count = (): number => this.lines().length;
  readonly line = (): VoiceLine | null => {
    const at = this.at();
    return at === null ? null : this.lines()[at]!;
  };
  readonly place = this.line;

  #matches({ text, id, expression = "" }: VoiceLine): boolean {
    const wanted = this.query().trim().toLowerCase();
    return wanted === "" || [text, id ?? "", expression].some((words) => words.toLowerCase().includes(wanted));
  }

  choose(index: number): void {
    const next = this.lines()[index];
    if (next === undefined) return;
    this.#chosen.set(keyOf(next));
    show(this.#studio, next.file, next.line);
  }

  step(by: number): void {
    const next = Math.max(0, Math.min(this.count() - 1, (this.at() ?? -1) + by));
    this.choose(next);
    this.table?.select({ row: next });
  }
}

/** Has values be there again when the game is opened the next time. */
function remembered(studio: Studio, name: string, values: { readonly [value: string]: Signal<any> }): void {
  const { memory } = studio;
  const last = memory.recall<{ [value: string]: Json }>(name) ?? {};
  for (const [value, kept] of Object.entries(last)) values[value]?.set(kept);
  const read = () => Object.fromEntries(Object.entries(values).map(([value, now]) => [value, now()])) as Json;
  cleanup(memory.attend(name, read));
  follow(() => JSON.stringify(read()), () => memory.touch());
}

const keyOf = (line: VoiceLine) => line.key ?? `${line.file}:${line.line}`;

/** Shows on the stage where something is said. */
function show(studio: Studio, file: string, line: number): void {
  // Only scenes are played.
  if (!file.endsWith(".scene.md")) return;
  const place = { line: line - 1, column: 0 };
  studio.follow(file, place);
  studio.look(file, place);
}

export class Reviewing {
  readonly texts: Texts;
  readonly voices: Recordings;

  constructor(
    readonly studio: Studio,
    rehearsal: Rehearsal,
  ) {
    this.texts = new Texts(studio, rehearsal);
    this.voices = new Recordings(studio);
    effect(() => {
      const queue = this.queue();
      if (queue === null || queue.at() === null) return;
      cleanup(keymap.bind({ "mod+enter": () => queue.step(1), "mod+shift+enter": () => queue.step(-1) }, { scope: "window", when: "always" }));
    });
  }

  /** What is gone through now. */
  queue(): Queue | null {
    const part = reviewed(this.studio);
    return part === null ? null : this[part];
  }
  /** Whether the one that is open is what the stage says. */
  staged(): boolean {
    const [open, on] = [this.queue()?.place() ?? null, this.studio.staging()];
    return open !== null && on !== null && open.file === on.file && open.line === on.at.line + 1;
  }
  language(): GameLanguage | null {
    return languageOf(this.studio, this.studio.tongue().tag);
  }
}

/** Has a list show the one that is open, as it comes back. */
export function held(queue: Queue & { table: DataTableRef | null }): (table: DataTableRef) => void {
  return (table) => {
    queue.table = table;
    queueMicrotask(() => {
      const row = untracked(queue.at);
      if (row !== null) table.select({ row });
    });
  };
}

