// The large preview: what is looked at in it, and what it can be gone through with.

import { type Accessor, batch, type Signal, signal } from "nsh";

import type { Aim } from "./hand";
import type { Item } from "./items";

/** By itself, or in a copy of what is on the stage. */
export type Way = "alone" | "staged";

const same = (one: Item, other: Item): boolean =>
  one.kind === other.kind && one.key === other.key && (one.kind !== "character" || other.kind !== "character" || one.expression === other.expression);

/** What another one is for, where that is not the line on the stage: a card of the script, a field of a form. */
export interface Goal {
  aim: (item: Item) => Aim;
  put: (item: Item) => void;
}

/** Looking writes nothing: closed again, everything is as it was. */
export class Viewer {
  readonly #item = signal<Item | null>(null);
  readonly way: Signal<Way> = signal<Way>("alone");
  /** What stays beside the others, to compare them with. */
  readonly held: Signal<Item | null> = signal<Item | null>(null);
  readonly #goal = signal<Goal | null>(null);
  #among: () => readonly Item[] = () => [];

  /** What is looked at; `null` while the preview is closed. */
  get item(): Accessor<Item | null> {
    return this.#item;
  }

  /** What its button does; `null` for the line on the stage. */
  get goal(): Accessor<Goal | null> {
    return this.#goal;
  }

  /** Shows one large; `among` are those around it, as they are listed now. */
  show(item: Item, among: () => readonly Item[] = () => [item], way: Way = "alone", goal: Goal | null = null): void {
    this.#among = among;
    batch(() => {
      this.#goal.set(goal);
      this.#item.set(item);
      this.held.set(null);
      this.way.set(way);
    });
  }

  /** Those around it. */
  around(): readonly Item[] {
    return this.#among();
  }

  /** Which of them it is, from 0; -1 for one that is not among them any more. */
  at(): number {
    const now = this.#item();
    return now === null ? -1 : this.around().findIndex((other) => same(other, now));
  }

  /** Goes to the one `by` further on, where there is one. */
  step(by: 1 | -1): void {
    const next = this.around()[this.at() + by];
    if (this.at() >= 0 && next !== undefined) this.#item.set(next);
  }

  /** Goes to one of those around it. */
  turn(item: Item): void {
    this.#item.set(item);
  }

  close(): void {
    batch(() => {
      this.#item.set(null);
      this.held.set(null);
    });
  }
}
