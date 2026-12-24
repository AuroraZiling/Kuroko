import { type Accessor, cleanup, computed, signal } from "nsh";
import { keptAt, type PartLayout, type PartName, rectOf, type Room, spotOf, type ThemeInfo, wholePart } from "kuroko-player-ui";

import type { Json } from "../native/types";
import type { Studio } from "../studio";
import { w } from "../words";

export type ScreenName = "title" | "dialogue" | "choices" | "menu";

/** The parts of each screen that can be moved, the first one chosen to begin with. */
export const SCREENS: { readonly [screen in ScreenName]: readonly PartName[] } = {
  title: ["title", "title_menu"],
  dialogue: ["dialogue", "nameplate"],
  choices: ["choices", "dialogue"],
  menu: ["menu"],
};

/** What a window of the size that layouts are made in has. */
export const WINDOW = { width: 1280, height: 720, compact: false } as const;
/** How wide a part is at least, and at most. */
export const WIDTHS = [160, 1280] as const;

/** How long the arrow keys rest before the part stays where they brought it. */
const NUDGED_MS = 400;

interface Size {
  width: number;
  height: number;
}

/** A side that is pulled, or all of the part. */
export type Hold = "all" | "left" | "right";

const between = (value: number, least: number, most: number) => Math.max(least, Math.min(Math.max(least, most), value));

/** The screens of a game while somebody arranges them: what is chosen, and what moves. */
export class Arranging {
  readonly #studio: Studio;
  readonly screen = signal<ScreenName>("title");
  readonly #part = signal<PartName>("title");
  /** What is moved, before it is written. */
  readonly #draft = signal<{ part: PartName; layout: PartLayout } | null>(null);
  /** The look with that in it. */
  readonly look: Accessor<ThemeInfo>;
  #rest: number | undefined;

  constructor(studio: Studio) {
    this.#studio = studio;
    this.look = computed(() => {
      const [{ look }, draft] = [studio.snapshot(), this.#draft()];
      return draft === null ? look : { ...look, layout: { ...look.layout, [draft.part]: draft.layout } };
    });
    cleanup(() => clearTimeout(this.#rest));
  }

  get part(): Accessor<PartName> {
    return this.#part;
  }

  open(screen: ScreenName): void {
    this.#settle();
    this.screen.set(screen);
    this.#part.set(SCREENS[screen][0]!);
  }

  choose(part: PartName): void {
    this.#settle();
    this.#part.set(part);
  }

  /** What the theme says of a part itself. */
  given(part: PartName): PartLayout | undefined {
    return this.#studio.snapshot().look.layout[part];
  }

  /** The part that moves, and what it keeps to now. */
  get moving(): Accessor<{ part: PartName; layout: PartLayout } | null> {
    return this.#draft;
  }

  set(part: PartName, layout: PartLayout | null): void {
    clearTimeout(this.#rest);
    this.#studio.setTheme(["layout", part], layout as Json);
    this.#draft.set(null);
  }

  /** Changes something of a part, and leaves the rest of it as it is. */
  change(part: PartName, change: PartLayout): void {
    this.set(part, { ...this.given(part), ...change });
  }

  /**
   * Shows a part that was at `from` moved by so much, or a side of it. `exactly` for steps of the keyboard, which the
   * middle does not catch.
   */
  drag(part: PartName, hold: Hold, from: Size & { x: number; y: number }, by: { x: number; y: number }, room: Room, exactly = false): void {
    const given = this.given(part);
    if (part === "nameplate") {
      // It is on the edge of the box: up and down it only leaves the line a little.
      const x = between(from.x + by.x, 0, room.width - from.width);
      const { anchor, offset } = keptAt({ x, y: 0, width: from.width, height: 0 }, { width: room.width, height: 1000 }, exactly);
      return this.#draft.set({ part, layout: { anchor, offset: [offset[0], Math.round(between(from.y + by.y, -24, 24))] } });
    }
    if (hold === "all") {
      const x = between(from.x + by.x, 0, room.width - from.width);
      const y = between(from.y + by.y, room.top ?? 0, room.height - from.height);
      const layout: PartLayout = { ...given, ...keptAt({ ...from, x, y }, room, exactly) };
      return this.#draft.set({ part, layout });
    }
    // Pulled at a side, one in the middle grows to both.
    const whole = wholePart(this.#studio.snapshot().look, part);
    const middle = !/left|right/.test(whole.anchor) && whole.offset[0] === 0;
    const more = Math.round(hold === "right" ? by.x : -by.x);
    const width = between(from.width + (middle ? 2 * more : more), WIDTHS[0], Math.min(WIDTHS[1], room.width));
    const grown = width - from.width;
    const x = middle ? from.x - grown / 2 : hold === "left" ? from.x - grown : from.x;
    this.#draft.set({ part, layout: { ...given, ...(middle ? {} : keptAt({ ...from, x, width }, room, exactly)), width: Math.round(width) } });
  }

  /** Writes what was moved. */
  drop(): void {
    const draft = this.#draft();
    if (draft !== null) this.set(draft.part, draft.layout);
  }

  /** Writes it once no further step comes. */
  dropSoon(): void {
    clearTimeout(this.#rest);
    this.#rest = setTimeout(() => this.drop(), NUDGED_MS);
  }

  letGo(): void {
    this.#draft.set(null);
  }

  #settle(): void {
    if (this.#rest !== undefined) this.drop();
    this.#rest = undefined;
  }

  /** Where a part of this size is. */
  rect(part: PartName, size: Size, room: Room, compact = false) {
    return rectOf(spotOf(this.look(), part, { compact }, room), size, room);
  }
}

/** Whole arrangements to begin with, by what they are called. */
export const READY: readonly { name: string; layout: ThemeInfo["layout"] }[] = [
  { name: w("As the player has it"), layout: {} },
  {
    name: w("In the middle"),
    layout: {
      title: { anchor: "top", offset: [0, 150], width: 1000 },
      title_menu: { anchor: "bottom", offset: [0, 64], width: 300 },
      dialogue: { anchor: "bottom", offset: [0, 36], width: 900 },
      nameplate: { anchor: "top", offset: [0, 0] },
      choices: { anchor: "center", offset: [0, 0], width: 520 },
      menu: { anchor: "top" },
    },
  },
  {
    name: w("To the side"),
    layout: {
      title: { anchor: "bottom-right", offset: [80, 300], width: 560 },
      title_menu: { anchor: "bottom-right", offset: [80, 72], width: 280 },
      dialogue: { anchor: "left", offset: [48, 40], width: 560 },
      nameplate: { anchor: "top-left", offset: [20, 0] },
      choices: { anchor: "right", offset: [72, 0], width: 460 },
      menu: { anchor: "right", width: 260 },
    },
  },
];
