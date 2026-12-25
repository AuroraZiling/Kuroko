import { type Accessor, cleanup, computed, signal } from "nsh";
import { anchorOf, keepsOf, keptAt, type PartLayout, type PartName, rectOf, type Room, spotOf, type ThemeInfo, wholePart } from "kuroko-player-ui";

import { Later } from "../later";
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

/** What of a part can be moved in an upright window. The rest of it the player puts there by itself. */
export const UPRIGHT: { readonly [part in PartName]: { readonly place: boolean; readonly width: boolean } } = {
  title: { place: true, width: true },
  title_menu: { place: true, width: true },
  dialogue: { place: false, width: false },
  nameplate: { place: true, width: false },
  choices: { place: true, width: false },
  menu: { place: false, width: false },
};

/** Which windows are shown, and how large. */
export type Shape = "both" | "wide" | "upright";
export type Zoom = "fit" | "actual";

/** How near a line of another part something is that is meant to be on it, in points. */
const NEAR = 8;

/** How long the arrow keys rest before the part stays where they brought it. */
const NUDGED_MS = 400;

interface Size {
  width: number;
  height: number;
}

interface Rect extends Size {
  x: number;
  y: number;
}

/** The lines that a part holds on to while it moves, in points of the window it is moved in. */
export interface Guides {
  upright: boolean;
  x: number | null;
  y: number | null;
}

/** How a part is moved: in which window, and by steps of the keyboard, which nothing catches. */
export interface Moving {
  upright?: boolean;
  exactly?: boolean;
}

/** A side that is pulled, or all of the part. */
export type Hold = "all" | "left" | "right";

const between = (value: number, least: number, most: number) => Math.max(least, Math.min(Math.max(least, most), value));

/** The screens of a game while somebody arranges them: what is chosen, and what moves. */
export class Arranging {
  readonly #studio: Studio;
  readonly screen = signal<ScreenName>("title");
  readonly shape = signal<Shape>("both");
  readonly zoom = signal<Zoom>("fit");
  /** A part that is dragged holds on to middles, and to the sides of the others. */
  readonly snapping = signal(true);
  /** The screens are shown without anything to arrange them by. */
  readonly clean = signal(false);
  readonly #guides = signal<Guides | null>(null);
  /** Where the parts of each window are now. */
  readonly #places = new Map<string, () => Rect>();
  readonly #part = signal<PartName>("title");
  /** What is moved, before it is written. */
  readonly #draft = signal<{ part: PartName; layout: PartLayout } | null>(null);
  /** The look with that in it. */
  readonly look: Accessor<ThemeInfo>;
  /** What the arrow keys moved, until it is written. */
  readonly #steps = new Later(NUDGED_MS);

  constructor(studio: Studio) {
    this.#studio = studio;
    this.look = computed(() => {
      const [{ look }, draft] = [studio.snapshot(), this.#draft()];
      return draft === null ? look : { ...look, layout: { ...look.layout, [draft.part]: draft.layout } };
    });
    cleanup(() => this.#steps.now());
  }

  get part(): Accessor<PartName> {
    return this.#part;
  }

  open(screen: ScreenName): void {
    this.#steps.now();
    this.screen.set(screen);
    this.#part.set(SCREENS[screen][0]!);
  }

  /** Also as it is taken by the hand: what the keys moved before is written by then. */
  choose(part: PartName): void {
    this.#steps.now();
    this.#part.set(part);
  }

  /** What the theme says of a part itself. */
  given(part: PartName): PartLayout | undefined {
    return this.#studio.snapshot().look.layout[part];
  }

  get guides(): Accessor<Guides | null> {
    return this.#guides;
  }

  /** Tells where a part of a window is, for the others to hold on to. Returns how to stop it. */
  place(part: PartName, upright: boolean, rect: () => Rect): () => void {
    const key = `${part} ${upright}`;
    this.#places.set(key, rect);
    return () => {
      if (this.#places.get(key) === rect) this.#places.delete(key);
    };
  }

  /** The part that moves, and what it keeps to now. */
  get moving(): Accessor<{ part: PartName; layout: PartLayout } | null> {
    return this.#draft;
  }

  set(part: PartName, layout: PartLayout | null): void {
    this.#steps.now();
    this.#studio.setTheme(["layout", part], layout as Json);
    this.letGo();
  }

  /** Lets go of some of what the theme says of a part. */
  forget(part: PartName, what: readonly (keyof PartLayout)[]): void {
    this.#steps.now();
    const rest = Object.entries(this.given(part) ?? {}).filter(([key]) => !what.includes(key as keyof PartLayout));
    this.set(part, rest.length > 0 ? (Object.fromEntries(rest) as PartLayout) : null);
  }

  /** Changes something of a part, and leaves the rest of it as it is. */
  change(part: PartName, change: PartLayout): void {
    this.#steps.now();
    this.set(part, { ...this.given(part), ...change });
  }

  /** How far something with `points` is from the nearest line of another part, and where that line is. */
  #nearest(part: PartName, upright: boolean, axis: "x" | "y", points: readonly number[]): { by: number; line: number } | null {
    if (part === "nameplate" || !this.snapping()) return null;
    let nearest: { by: number; line: number } | null = null;
    for (const other of SCREENS[this.screen()]) {
      const rect = other === part || other === "nameplate" ? undefined : this.#places.get(`${other} ${upright}`)?.();
      if (rect === undefined) continue;
      const [start, length] = axis === "x" ? [rect.x, rect.width] : [rect.y, rect.height];
      for (const line of [start, start + length / 2, start + length]) {
        for (const point of points) {
          const by = line - point;
          if (Math.abs(by) <= NEAR && Math.abs(by) < Math.abs(nearest?.by ?? Infinity)) nearest = { by, line };
        }
      }
    }
    return nearest;
  }

  /** Shows a part that was at `from` moved by so much, or a side of it. */
  drag(part: PartName, hold: Hold, from: Rect, by: { x: number; y: number }, room: Room, { upright = false, exactly = !this.snapping() }: Moving = {}): void {
    const given = this.given(part);
    if (part === "nameplate") {
      // It is on the edge of the box: up and down it only leaves the line a little.
      const x = between(from.x + by.x, 0, room.width - from.width);
      const { anchor, offset } = keptAt({ x, y: 0, width: from.width, height: 0 }, { width: room.width, height: 1000 }, exactly);
      return this.#draft.set({ part, layout: { anchor, offset: [offset[0], Math.round(between(from.y + by.y, -24, 24))] } });
    }
    if (hold === "all") {
      let x = between(from.x + by.x, 0, room.width - from.width);
      let y = between(from.y + by.y, room.top ?? 0, room.height - from.height);
      const lines = exactly ? null : this.#nearest(part, upright, "x", [x, x + from.width / 2, x + from.width]);
      // Only on the title screen the parts are in one room, from the top down.
      const rows = exactly || this.screen() !== "title" ? null : this.#nearest(part, upright, "y", [y, y + from.height / 2, y + from.height]);
      x += lines?.by ?? 0;
      y += rows?.by ?? 0;
      const kept = keptAt({ ...from, x, y }, room, exactly);
      const middle = { x: keepsOf(kept.anchor).x === "center" && kept.offset[0] === 0, y: keepsOf(kept.anchor).y === "center" && kept.offset[1] === 0 };
      this.#guides.set({
        upright,
        x: middle.x ? room.width / 2 : (lines?.line ?? null),
        y: this.screen() !== "title" ? null : middle.y ? room.height / 2 : (rows?.line ?? null),
      });
      return this.#draft.set({ part, layout: { ...given, ...(upright ? this.#fromUpright(part, kept, by, room) : kept) } });
    }
    // Pulled at a side, one in the middle grows to both.
    const whole = wholePart(this.#studio.snapshot().look, part);
    const middle = !/left|right/.test(whole.anchor) && whole.offset[0] === 0;
    const side = hold === "right" ? from.x + from.width : from.x;
    const line = exactly ? null : this.#nearest(part, upright, "x", [side + by.x]);
    this.#guides.set({ upright, x: line?.line ?? null, y: null });
    const pulled = by.x + (line?.by ?? 0);
    const more = Math.round(hold === "right" ? pulled : -pulled);
    const width = between(from.width + (middle ? 2 * more : more), WIDTHS[0], Math.min(WIDTHS[1], room.width));
    const grown = width - from.width;
    const x = middle ? from.x - grown / 2 : hold === "left" ? from.x - grown : from.x;
    this.#draft.set({ part, layout: { ...given, ...(middle || upright ? {} : keptAt({ ...from, x, width }, room, exactly)), width: Math.round(width) } });
  }

  /**
   * What a part keeps to that was moved in an upright window. Both windows share one arrangement: there the distances to
   * the sides are as much smaller as the window is, and what was not moved stays as it is.
   */
  #fromUpright(part: PartName, { anchor, offset }: Required<Pick<PartLayout, "anchor" | "offset">>, by: { x: number; y: number }, room: Room): PartLayout {
    const now = wholePart(this.look(), part);
    const [next, before] = [keepsOf(anchor), keepsOf(now.anchor)];
    const smaller = Math.min(1, room.width / WINDOW.width);
    // The options are always in the middle there.
    const [across, down] = [by.x !== 0 && part !== "choices", by.y !== 0];
    return {
      anchor: anchorOf({ x: across ? next.x : before.x, y: down ? next.y : before.y }),
      offset: [
        across ? (next.x === "center" ? 0 : Math.round(offset[0] / smaller)) : now.offset[0],
        down ? (next.y === "center" ? Math.round(offset[1] / smaller) : offset[1]) : now.offset[1],
      ],
    };
  }

  /** Writes what was moved. */
  drop(): void {
    const draft = this.#draft();
    if (draft !== null) this.set(draft.part, draft.layout);
  }

  /** Writes it once no further step comes, or before anything else is done. */
  dropSoon(): void {
    this.#steps.put(() => this.drop());
  }

  letGo(): void {
    this.#draft.set(null);
    this.#guides.set(null);
  }

  /** Where a part of this size is. */
  rect(part: PartName, size: Size, room: Room, upright = false): Rect {
    return rectOf(spotOf(this.look(), part, { compact: upright && part !== "nameplate" }, room), size, room);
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
