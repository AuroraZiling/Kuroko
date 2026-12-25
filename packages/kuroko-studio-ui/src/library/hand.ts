// What the writer has in hand: something of a list, on its way into the script or onto the stage.

import { type Signal, signal, type ViewRef } from "nsh";
import type { Backdrop } from "kuroko-player-ui";

import type { Item } from "./items";

/** A place in the window. */
export interface Point {
  x: number;
  y: number;
}

/** What letting go would do. */
export interface Landing {
  /** Whether it can be put there at all. */
  lands: boolean;
  /** What it does there, or what is in the way, in a few words. */
  says?: string;
  /** The place shows it as it would be: there is no need for its picture at the pointer too. */
  drawn?: boolean;
}

/** What putting something in at the line on the stage would do. */
export interface Aim {
  /** `replace`: it takes the place of another of its kind. `nothing`: it is there already. */
  does: "insert" | "replace" | "nothing";
  /** Where, or in whose place, in a few words. */
  says: string;
}

/** Somewhere things can be put. */
export interface Place {
  /** What would happen at a point, shown there too; `null` when the point is somewhere else. */
  over: (item: Item, page: Point) => Landing | null;
  /** The pointer went away: nothing is shown any more. */
  leave: () => void;
  drop: (item: Item) => void;
}

export interface Held extends Point {
  item: Item;
  landing: Landing | null;
}

export class Hand {
  readonly held: Signal<Held | null> = signal<Held | null>(null);
  /** Whether there is something in it. */
  readonly holding: Signal<boolean> = signal(false);
  readonly #places = new Set<Place>();
  #at: Place | null = null;
  /** Puts something in at the line on the stage, without carrying it. */
  put: (item: Item) => void = () => {};
  /** What `put` would do now. */
  aim: (item: Item) => Aim = () => ({ does: "insert", says: "" });
  /** The picture that is on the stage. */
  scenery: () => Backdrop | null = () => null;

  /** Things can be put here from now on. Returns what ends that. */
  place(place: Place): () => void {
    this.#places.add(place);
    return () => {
      this.#places.delete(place);
      if (this.#at === place) this.#at = null;
    };
  }

  lift(item: Item, page: Point): void {
    this.held.set({ item, ...page, landing: null });
    this.holding.set(true);
    this.carry(page);
  }

  carry(page: Point): void {
    const held = this.held();
    if (held === null) return;
    let [at, landing]: [Place | null, Landing | null] = [null, null];
    for (const place of this.#places) {
      landing = place.over(held.item, page);
      if (landing === null) continue;
      at = place;
      break;
    }
    if (this.#at !== at) this.#at?.leave();
    this.#at = at;
    this.held.set({ item: held.item, ...page, landing });
  }

  letGo(): void {
    const held = this.held();
    if (held === null) return;
    const at = this.#at;
    if (at === null || !held.landing?.lands) return this.forget();
    this.#at = null;
    at.drop(held.item);
    this.#empty();
  }

  /** Puts it back where it came from. */
  forget(): void {
    this.#at?.leave();
    this.#at = null;
    this.#empty();
  }

  #empty(): void {
    this.held.set(null);
    this.holding.set(false);
  }
}

/** Where a view is in the window. It is measured whenever it is asked for, and known a moment later. */
export class Spot {
  #view: () => ViewRef | null | undefined;
  #rect: (Point & { width: number; height: number }) | null = null;
  #asked = false;

  constructor(view: () => ViewRef | null | undefined) {
    this.#view = view;
  }

  /** Where it was the last time. */
  rect(): (Point & { width: number; height: number }) | null {
    this.#measure();
    return this.#rect;
  }

  has({ x, y }: Point): boolean {
    const rect = this.rect();
    return rect !== null && x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;
  }

  #measure(): void {
    if (this.#asked) return;
    const measured = this.#view()?.measure();
    if (!measured) {
      this.#rect = null;
      return;
    }
    this.#asked = true;
    measured
      .then((now) => {
        this.#rect = now && { ...now.pagePosition, width: now.bounds.size.width, height: now.bounds.size.height };
      })
      .catch(() => (this.#rect = null))
      .finally(() => (this.#asked = false));
  }
}
