// What the script speaks of, to be looked up without leaving it: somebody, a word of the glossary, a page of the notes.
// Some of it can stay beside the script while the writer goes on.

import { type Signal, signal } from "nsh";

import type { CharacterCard, GlossaryPage, Json, LorePage } from "./native/types";
import type { Studio } from "./studio";

export type Referent =
  /** Somebody, by any of their names. */
  | { kind: "person"; name: string }
  /** What `{term:…}` calls an entry. */
  | { kind: "term"; key: string }
  /** A page of the notes, by its file. */
  | { kind: "page"; file: string };

/** What the game knows of it: `null` where it has no such thing. */
export type Known = { person: CharacterCard; page?: undefined } | { page: LorePage | GlossaryPage; person?: undefined };

/** So many stay beside the script. */
const MOST = 3;

const keyOf = (about: Referent): string => `${about.kind}/${about.kind === "person" ? about.name : about.kind === "term" ? about.key : about.file}`;

export class References {
  readonly #studio: Studio;
  /** What stays beside the script, the last first. */
  readonly kept: Signal<readonly Referent[]>;

  constructor(studio: Studio) {
    this.#studio = studio;
    const before = studio.memory.recall<readonly Referent[]>("references");
    this.kept = signal<readonly Referent[]>(Array.isArray(before) ? (before as Referent[]).filter((about) => this.of(about) !== null).slice(0, MOST) : []);
    studio.memory.attend("references", () => this.kept() as unknown as Json);
  }

  of(about: Referent): Known | null {
    const { characters, lore, glossary } = this.#studio.snapshot();
    if (about.kind === "person") {
      const person = characters.find(({ id, name, aliases }) => [id, name, ...aliases].includes(about.name));
      return person === undefined ? null : { person };
    }
    const page = about.kind === "term" ? glossary.find(({ key }) => key === about.key) : [...lore, ...glossary].find(({ file }) => file === about.file);
    return page === undefined ? null : { page };
  }

  /** One thing has one name here, whatever the script called it. */
  #usual(about: Referent): Referent {
    const known = this.of(about);
    if (known === null) return about;
    return known.person ? { kind: "person", name: known.person.id } : { kind: "page", file: known.page!.file };
  }

  has(about: Referent): boolean {
    const key = keyOf(this.#usual(about));
    return this.kept().some((other) => keyOf(other) === key);
  }

  /** Keeps it beside the script, or no longer. */
  keep(about: Referent, on: boolean): void {
    const one = this.#usual(about);
    const others = this.kept().filter((other) => keyOf(other) !== keyOf(one));
    this.kept.set(on ? [one, ...others].slice(0, MOST) : others);
    this.#studio.memory.touch();
  }

  /** Opens all of it where it is written. */
  open(about: Referent): void {
    const known = this.of(about);
    if (known?.person) this.#studio.openPerson(known.person.id);
    else if (known?.page) this.#studio.openPage(known.page.file);
  }

  /** Makes what the script speaks of already. */
  make(about: Referent, words: string): void {
    this.#studio.called.set(words);
    this.#studio.making.set(about.kind === "person" ? "character" : "entry");
  }
}
