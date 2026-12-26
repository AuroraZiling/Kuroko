// Files on their way into the game. Whatever has a name already stays, unless the writer says that a file is to take its
// place; nothing is written before all of them have a name of their own.

import { type Accessor, computed, signal, type Signal } from "nsh";
import type { Layer } from "kuroko-player-ui";

import { keyFor, split } from "../files";

/** What has a name already. */
export interface There {
  /** Exactly as the game writes it. */
  key: string;
  /** Another string once it is another picture or sound. */
  version: string | null;
  layers: Layer[];
  /** What it takes along when it is replaced, in a line. */
  uses?: string;
}

/** What the files become: assets of a kind, or the expressions of somebody. */
export interface Receiver {
  /** Where they go, in words. */
  title: string;
  /** Whether they are pictures. */
  pictured: boolean;
  /** What else changes with one that is replaced. */
  about: string;
  /** What is called `key`, or would be the same file on a disk that knows no capitals. */
  there(key: string): There | null;
  /** Writes them: all, or none. */
  take(files: readonly Taken[]): Placed[] | null;
}

/** A file with the name it is to have. */
export interface Taken {
  key: string;
  from: string;
  /** Whether it takes the place of what is there. */
  over: boolean;
  /** The version of that which the writer saw. */
  was: string | null;
}

/** What came of a file. */
export interface Placed {
  key: string;
  file: string;
}

export type Does = "add" | "replace" | "both" | "skip";

/** One of the files. */
export interface Arrival {
  from: string;
  /** What it is called where it comes from. */
  name: string;
  /** What the game would call it. */
  key: string;
  there: There | null;
  /** Whether one before it wants the same name. */
  twin: boolean;
  does: Does;
  /** Its name where it does not get `key`. */
  other: string;
}

/** What is asked. */
export interface Asked {
  receiver: Receiver;
  arrivals: readonly Arrival[];
  /** Whether a file was chosen for exactly this one: it is replaced, or nothing is done. */
  only: boolean;
  /** What is there became something else while this was open. */
  stale: boolean;
}

/** What is wrong with the name of an arrival. */
export type Trouble = "none" | "taken" | null;

const stem = (name: string) => (name.includes(".") ? name.slice(0, name.lastIndexOf(".")) : name);

export class Arriving {
  readonly #asked: Signal<Asked | null> = signal<Asked | null>(null);
  readonly troubles: Accessor<Trouble[]>;
  #settle: ((placed: Placed[]) => void) | null = null;
  readonly #sync: () => void;

  /** `sync` takes in what others wrote. */
  constructor(sync: () => void) {
    this.#sync = sync;
    this.troubles = computed(() => {
      const asked = this.#asked();
      return asked === null ? [] : asked.arrivals.map((_, at) => troubleOf(asked, at));
    });
  }

  get asked(): Accessor<Asked | null> {
    return this.#asked;
  }

  /** How many files would be written. */
  readonly count = (): number => (this.#asked()?.arrivals ?? []).filter(({ does }) => does !== "skip").length;

  /** Takes files in under their own names. Asks where one is taken. What came of them; nothing when it was called off. */
  bring(receiver: Receiver, files: readonly string[]): Promise<Placed[]> {
    if (files.length === 0) return Promise.resolve([]);
    this.#sync();
    const arrivals = arrange(receiver, files);
    const plain = arrivals.every(({ does, key }) => does === "add" && key !== "");
    return this.#begin({ receiver, arrivals, only: false, stale: false }, plain);
  }

  /** Puts a file where `key` is, for everything that uses it. Asks first, unless there is nothing yet. */
  replace(receiver: Receiver, key: string, from: string): Promise<Placed[]> {
    this.#sync();
    const there = receiver.there(key);
    const arrival: Arrival = { from, name: split(from).name, key, there, twin: false, does: there === null ? "add" : "replace", other: key };
    return this.#begin({ receiver, arrivals: [arrival], only: true, stale: false }, there === null);
  }

  /** Puts a file where `key` is without asking: the writer has compared it with what was there, `was`. Where that is another one by now it is asked for once more. */
  replaceSeen(receiver: Receiver, key: string, from: string, was: string | null): Promise<Placed[]> {
    this.#sync();
    const there = receiver.there(key);
    const arrival: Arrival = { from, name: split(from).name, key, there, twin: false, does: there === null ? "add" : "replace", other: key };
    const same = (there?.version ?? null) === was;
    return this.#begin({ receiver, arrivals: [arrival], only: true, stale: !same }, same);
  }

  #begin(asked: Asked, plain: boolean): Promise<Placed[]> {
    this.cancel();
    if (plain) return Promise.resolve(asked.receiver.take(wanted(asked.arrivals)) ?? []);
    return new Promise((settle) => {
      this.#settle = settle;
      this.#asked.set(asked);
    });
  }

  /** Says what becomes of one of them. */
  decide(at: number, change: Partial<Pick<Arrival, "does" | "other">>): void {
    const asked = this.#asked();
    if (asked === null) return;
    this.#asked.set({ ...asked, arrivals: asked.arrivals.map((arrival, i) => (i === at ? { ...arrival, ...change } : arrival)) });
  }

  /** Writes them, unless something became another since it was looked at: then that is shown first. */
  confirm(): void {
    const asked = this.#asked();
    if (asked === null) return;
    this.#sync();
    const now = asked.arrivals.map((arrival) => ({ ...arrival, there: asked.receiver.there(arrival.key) }));
    if (now.some(({ there }, i) => there?.version !== asked.arrivals[i]!.there?.version)) {
      const arrivals = now.map((arrival, i) => {
        if (arrival.there?.version === asked.arrivals[i]!.there?.version) return arrival;
        if (asked.only) return { ...arrival, does: arrival.there === null ? ("add" as const) : ("replace" as const) };
        return { ...arrival, does: arrival.there === null && !arrival.twin ? ("add" as const) : ("both" as const) };
      });
      this.#asked.set({ ...asked, arrivals, stale: true });
      return;
    }
    if (this.troubles().some((trouble) => trouble !== null)) return;
    const placed = asked.receiver.take(wanted(asked.arrivals));
    // Where it failed nothing was written, and the writer can choose again.
    if (placed === null) return;
    this.#end(placed);
  }

  cancel(): void {
    this.#end([]);
  }

  #end(placed: Placed[]): void {
    const settle = this.#settle;
    this.#settle = null;
    this.#asked.set(null);
    settle?.(placed);
  }
}

/** The name an arrival gets; `null` for one that stays out. */
export function nameOf({ does, key, there, other }: Arrival): string | null {
  if (does === "skip") return null;
  return does === "replace" ? (there?.key ?? key) : does === "both" ? keyFor(other) : key;
}

const wanted = (arrivals: readonly Arrival[]): Taken[] =>
  arrivals.flatMap((arrival) => {
    const key = nameOf(arrival);
    return key === null ? [] : [{ key, from: arrival.from, over: arrival.does === "replace", was: arrival.does === "replace" ? (arrival.there?.version ?? null) : null }];
  });

/** What the files would be called, each with a name nothing has. */
function arrange(receiver: Receiver, files: readonly string[]): Arrival[] {
  const names = new Set<string>();
  const free = (key: string) => {
    let name = key;
    for (let count = 2; names.has(name) || receiver.there(name) !== null; count += 1) name = `${key}_${count}`;
    return name;
  };
  return files.map((from) => {
    const { name } = split(from);
    const key = keyFor(stem(name));
    const there = key === "" ? null : receiver.there(key);
    const twin = names.has(key);
    const other = key === "" ? "" : free(key);
    const does = key !== "" && there === null && !twin ? "add" : "both";
    names.add(does === "add" ? key : other);
    return { from, name, key, there, twin, does, other };
  });
}

function troubleOf({ arrivals, receiver }: Asked, at: number): Trouble {
  const arrival = arrivals[at]!;
  const name = nameOf(arrival);
  if (name === null || arrival.does === "replace") return null;
  if (name === "") return "none";
  const twin = arrivals.some((other, i) => i !== at && nameOf(other) === name && (i < at || other.does !== "both"));
  return twin || receiver.there(name) !== null ? "taken" : null;
}
