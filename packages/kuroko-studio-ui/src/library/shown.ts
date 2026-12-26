// What the lists of the library show. Groups, counts, what is chosen and whether nothing is found all come from here, so
// that they cannot tell different stories.

import { type Accessor, computed, effect, signal, type Signal, type ViewRef } from "nsh";
import { follow } from "kuroko-player-ui";

import type { AssetKind, Json, MissingAsset, Snapshot } from "../native/types";
import { remember, settings } from "../settings";
import type { Studio } from "../studio";
import { spaced } from "./items";
import type { FileKind, Item } from "./items";

/** A file of the game: one that is there, or one the script asks for. */
export interface Entry {
  kind: FileKind;
  key: string;
  file: string | null;
  missing: MissingAsset | null;
  /** How often each file of the game comes to it; what the player finds by itself is under no name. */
  uses: { readonly [file: string]: number };
}

/** Which of them are listed. */
export type Filter = "all" | "scene" | "used" | "unused" | "missing" | "pinned" | "recent";
export type Order = "name" | "type" | "new";

/** How somebody has the library of one game, on this computer. */
export interface Habits {
  /** Pictures side by side, or a line for each. */
  view: "grid" | "list";
  size: "small" | "medium" | "large";
  order: Order;
  /** What stays at hand, as `kind/key`. */
  pins: readonly string[];
  /** What was put into the script, the last first. */
  recent: readonly string[];
  /** What was written out of the menus of the script, the last first, by what these call it. */
  written: readonly string[];
  /** When files were taken in, in milliseconds. */
  brought: { readonly [id: string]: number };
}

const HABITS: Habits = { view: "grid", size: "medium", order: "name", pins: [], recent: [], written: [], brought: {} };
/** How much of what was used, and of what came in, is remembered. */
const [RECENT, BROUGHT, WRITTEN] = [40, 400, 12];

/** A kind and a name: two of them can have the same name in two kinds. */
export const idOf = ({ kind, key }: { kind: string; key: string }): string => `${kind}/${key}`;

/** The kind and the name of an id. */
const parted = (id: string): [string, string] => [id.slice(0, id.indexOf("/")), id.slice(id.indexOf("/") + 1)];

/** How often it is used, in all. */
export const usesOf = (entry: Entry): number => Object.values(entry.uses).reduce((sum, count) => sum + count, 0);

/** How the format of its file is called. */
export const formatOf = (entry: Entry): string => /\.([^./]+)$/.exec(entry.file ?? "")?.[1]?.toLowerCase() ?? "";

/** How long what was sought may take to be in its list. */
const SEEKING_MS = 1500;

/** Brings what somebody was led to into view, once it is there. */
export function broughtUp(library: Library, id: () => string): (view: ViewRef) => void {
  let view: ViewRef | undefined;
  effect(() => {
    const sought = library.sought();
    if (sought === null || sought.id !== id() || Date.now() - sought.at > SEEKING_MS) return;
    requestAnimationFrame(() => requestAnimationFrame(() => view?.reveal({ vertical: "center", animated: false })));
  });
  return (ref) => {
    view = ref;
  };
}

/** A file of the game by its name, as its list has it; also one that is still to be made. */
export function entryOf(studio: Studio, kind: string, key: string): Entry | null {
  const { assets, unresolved } = studio.snapshot();
  const is = (one: { kind: string | null; key: string }) => one.kind === kind && one.key === key;
  const there = assets.find(is);
  if (there !== undefined) return { kind: kind as FileKind, key, file: there.file, missing: null, uses: there.uses };
  const missing = unresolved.find(is);
  return missing === undefined ? null : { kind: kind as FileKind, key, file: null, missing, uses: missing.places };
}

/** The library of a game: what is known of its files on this computer, and what its lists show. */
export class Library {
  readonly #studio: Studio;
  readonly #lists = new Map<string, Listing>();
  /** What the writer looks at the places of, or is asked about before something becomes of it. */
  readonly asked: Signal<Asked | null> = signal<Asked | null>(null);
  /** What somebody was led to, by its id, and when: its list shows it. */
  readonly sought: Signal<{ id: string; at: number } | null> = signal<{ id: string; at: number } | null>(null);

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  habits(): Habits {
    return { ...HABITS, ...settings().library[this.#studio.snapshot().folder] };
  }

  /** Keeps something of how the library is, for this game. */
  keep(change: Partial<Habits>): void {
    remember({ library: { ...settings().library, [this.#studio.snapshot().folder]: { ...this.habits(), ...change } } });
  }

  /** The list called `name`. It is as it was left when it is opened again. */
  list(name: string): Listing {
    let list = this.#lists.get(name);
    if (list !== undefined) return list;
    this.#lists.set(name, (list = new Listing(this.#studio, this)));
    // What was looked at last is looked at again. It may be gone by now.
    const { memory } = this.#studio;
    const { chosen } = list;
    const last = memory.recall<{ [list: string]: string }>("asset")?.[name];
    if (typeof last === "string" && entryOf(this.#studio, ...parted(last)) !== null) chosen.set([last]);
    memory.attend("asset", () => {
      const each = [...this.#lists].flatMap(([name, { chosen }]) => (chosen().length === 1 ? [[name, chosen()[0]!]] : []));
      return Object.fromEntries(each) as Json;
    });
    follow(chosen, () => memory.touch());
    return list;
  }

  /** Has a list show one of what is in it, whatever was looked for there. */
  seek(name: "pictures" | "sound" | "variables" | "texts", id: string): void {
    if (name === "pictures" || name === "sound") {
      const { query, filter, chosen } = this.list(name);
      query.set("");
      filter.set("all");
      chosen.set([id]);
    }
    this.sought.set({ id, at: Date.now() });
  }

  pinned(id: string): boolean {
    return this.habits().pins.includes(id);
  }

  /** Has them at hand, or no longer. */
  pin(ids: readonly string[], on: boolean): void {
    const others = this.habits().pins.filter((id) => !ids.includes(id));
    this.keep({ pins: on ? [...others, ...ids] : others });
  }

  /** Something was put into the script. */
  used(item: Item): void {
    if (item.kind === "variable" || item.kind === "animation" || item.kind === "character") return;
    const id = idOf(item);
    this.keep({ recent: [id, ...this.habits().recent.filter((other) => other !== id)].slice(0, RECENT) });
  }

  /** Something was written out of the menus of the script. */
  wrote(insert: string, item?: Item): void {
    this.keep({ written: [insert, ...this.habits().written.filter((other) => other !== insert)].slice(0, WRITTEN) });
    if (item !== undefined) this.used(item);
  }

  /** Files were taken into the game. */
  brought(kind: string, keys: readonly string[]): void {
    const now = Date.now();
    const all = Object.entries({ ...this.habits().brought, ...Object.fromEntries(keys.map((key) => [idOf({ kind, key }), now])) });
    this.keep({ brought: Object.fromEntries(all.sort(([, one], [, other]) => other - one).slice(0, BROUGHT)) });
  }

  /** Something is called something else now. */
  renamed(kind: string, key: string, to: string): void {
    const [old, id] = [idOf({ kind, key }), idOf({ kind, key: to })];
    const { pins, recent, brought } = this.habits();
    const change = (ids: readonly string[]) => ids.map((other) => (other === old ? id : other));
    this.keep({ pins: change(pins), recent: change(recent), brought: Object.fromEntries(Object.entries(brought).map(([other, at]) => [other === old ? id : other, at])) });
  }
}

/** Something of the library the writer is asked about, or told about. */
export interface Asked {
  what: "uses" | "rename" | "remove";
  entries: readonly Named[];
}

/** A file, or a face that is made of some, by its kind and its name. */
export type Named = Omit<Entry, "kind" | "uses"> & { kind: AssetKind };

/** One list: what is looked for in it, and what is chosen. */
export class Listing {
  readonly #studio: Studio;
  readonly #library: Library;
  readonly query: Signal<string> = signal("");
  readonly filter: Signal<Filter> = signal<Filter>("all");
  /** What is chosen, by id. The last is the one that was pressed last. */
  readonly chosen: Signal<readonly string[]> = signal<readonly string[]>([]);
  readonly #found: Accessor<Map<string, Entry[]>>;

  constructor(studio: Studio, library: Library) {
    this.#studio = studio;
    this.#library = library;
    this.#found = computed(() => this.#entries());
  }

  /** Something is looked for, or only some are shown. */
  narrowed(): boolean {
    return this.query().trim() !== "" || this.filter() !== "all";
  }

  /** Whether a name is what is looked for, as it is written or as it is read. */
  named(name: string): boolean {
    return `${name} ${spaced(name)}`.toLowerCase().includes(this.query().trim().toLowerCase());
  }

  /** What is listed of a kind. */
  entries(kind: string): readonly Entry[] {
    return this.#found().get(kind) ?? [];
  }

  /** The movements that are listed. They are files of their own, which nothing else here is known of. */
  movements(): string[] {
    return this.filter() === "all" ? Object.keys(this.#studio.snapshot().animations).filter((name) => this.named(name)) : [];
  }

  /** What is chosen and can be seen. What is not listed is never chosen. */
  picked(kinds: readonly string[]): Entry[] {
    const chosen = this.chosen();
    const seen = kinds.flatMap((kind) => this.entries(kind));
    return chosen.flatMap((id) => seen.find((entry) => idOf(entry) === id) ?? []);
  }

  /** Lets go of what is not listed any more. It does not come back by itself with the list. */
  prune(kinds: readonly string[]): void {
    const left = this.picked(kinds).map(idOf);
    if (left.length < this.chosen().length) this.chosen.set(left);
  }

  /** Chooses one: alone, together with the others, or with all from the one before to it. */
  choose(entry: Entry, kinds: readonly string[], how: "alone" | "too" | "through" = "alone"): void {
    const id = idOf(entry);
    const chosen = this.chosen();
    if (how === "too") return this.chosen.set(chosen.includes(id) ? chosen.filter((other) => other !== id) : [...chosen, id]);
    const last = chosen.at(-1);
    if (how === "alone" || last === undefined) return this.chosen.set([id]);
    const all = kinds.flatMap((kind) => this.entries(kind)).map(idOf);
    const [from, to] = [all.indexOf(last), all.indexOf(id)];
    const between = all.slice(Math.min(from, to), Math.max(from, to) + 1);
    this.chosen.set([...chosen.filter((other) => !between.includes(other)), ...between.filter((other) => other !== id), id]);
  }

  #entries(): Map<string, Entry[]> {
    const studio = this.#studio;
    const { assets, unresolved } = studio.snapshot();
    const { order, pins, recent, brought } = this.#library.habits();
    const [filter, scene] = [this.filter(), studio.scene()];
    const all: Entry[] = [
      ...assets.map(({ kind, key, file, uses }) => ({ kind: kind as FileKind, key, file, missing: null, uses })),
      ...unresolved.map((missing) => ({ kind: missing.kind as FileKind, key: missing.key, file: null, missing, uses: missing.places })),
    ];
    const shown = (entry: Entry): boolean => {
      switch (filter) {
        case "all":
          return true;
        case "scene":
          return scene !== null && (entry.uses[scene] ?? 0) > 0;
        case "used":
          return usesOf(entry) > 0;
        case "unused":
          return usesOf(entry) === 0;
        case "missing":
          return entry.missing !== null;
        case "pinned":
          return pins.includes(idOf(entry));
        case "recent":
          return recent.includes(idOf(entry));
      }
    };
    // Files are listed by name already. Those that are still to be made are last, whatever the order.
    const rank = (entry: Entry): number | string => {
      if (filter === "recent") return recent.indexOf(idOf(entry));
      if (order === "new") return -(brought[idOf(entry)] ?? 0);
      return order === "type" ? formatOf(entry) : 0;
    };
    const found = new Map<string, Entry[]>();
    for (const entry of all) {
      if (!this.named(entry.key) || !shown(entry)) continue;
      const group = found.get(entry.kind);
      if (group === undefined) found.set(entry.kind, [entry]);
      else group.push(entry);
    }
    for (const group of found.values()) {
      const by = new Map(group.map((entry) => [entry, rank(entry)]));
      group.sort((one, other) => {
        if ((one.missing === null) !== (other.missing === null)) return one.missing === null ? -1 : 1;
        const [a, b] = [by.get(one)!, by.get(other)!];
        return a < b ? -1 : a > b ? 1 : 0;
      });
    }
    return found;
  }
}

/** How many files there are of a few kinds, with those that are still to be made. */
export function filesIn({ assets, unresolved }: Snapshot, kinds: readonly string[]): number {
  return [...assets, ...unresolved].filter(({ kind }) => kind !== null && kinds.includes(kind)).length;
}
