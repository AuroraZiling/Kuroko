// Moving among the controls without a pointer or a keyboard. NSH moves the focus only as Tab does, so every control
// says here that it is there: a controller goes to the nearest one in a direction, and presses it.

import { type Accessor, cleanup, context, signal, untracked, type ViewRef } from "nsh";

import { follow } from "../follow";

export type Way = "up" | "down" | "left" | "right";

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Something to press, or to slide between two ends. */
export interface Reached {
  enabled: () => boolean;
  press?: () => void;
  /** A controller came to it. */
  marked?: () => void;
  /** Changes its value one step to the right, or with -1 to the left. */
  slide?: (by: 1 | -1) => void;
  /** A controller comes here first, as to the options of a menu. */
  leads?: boolean;
  /** Gives it the keyboard's focus, where its view cannot. */
  focus?: () => void;
}

/** What lies over all that is under it, such as a dialog: only its own controls are within reach. */
export interface LayerOptions {
  /** Whether it is there, and not on its way out. */
  open: () => boolean;
  close?: () => void;
  /** Goes to the page after or before this one. */
  turn?: (by: 1 | -1) => void;
  /** Moves what can only be read, once there is nothing to go to above or below it. */
  scroll?: (by: 1 | -1) => void;
}

interface Layer extends LayerOptions {
  /** Counts up with each that opens: the last one is over the others. */
  since: number;
}

interface Control extends Reached {
  layer: Layer;
  /** What stands beside the rest, as the pages of the menu do: only left and right lead in and out. */
  aside: boolean;
  view: ViewRef | null;
}

/** How much farther something beside the way seems than something ahead. */
const ASIDE = 3;

/** Which of `others` is next to `from` in a direction; -1 for none. */
export function nearest(from: Rect, others: readonly Rect[], way: Way): number {
  const upright = way === "up" || way === "down";
  const onward = way === "down" || way === "right";
  /** The start and end of something along the way, and across it. */
  const spans = ({ x, y, width, height }: Rect) => {
    const [across, down] = [[x, x + width], [y, y + height]] as const;
    const along = upright ? down : across;
    return { along: onward ? along : ([-along[1], -along[0]] as const), across: upright ? across : down };
  };
  const here = spans(from);
  const middle = ([start, end]: readonly [number, number]) => (start + end) / 2;
  let [best, least] = [-1, Number.POSITIVE_INFINITY];
  others.forEach((other, index) => {
    const there = spans(other);
    if (middle(there.along) <= middle(here.along) || there.along[0] < here.along[0] + 1) return;
    const ahead = Math.max(0, there.along[0] - here.along[1]);
    const beside = Math.max(0, there.across[0] - here.across[1], here.across[0] - there.across[1]);
    // It is at the side of this one, and not ahead of it.
    if (beside > 0 && middle(there.along) <= here.along[1]) return;
    const off = Math.abs(middle(there.across) - middle(here.across));
    const far = ahead + beside * ASIDE + off / 20;
    if (far < least) [best, least] = [index, far];
  });
  return best;
}

/** The controls within reach, and the one a controller is at. */
export class Reach {
  readonly base: Layer = { since: 0, open: () => true };
  readonly #layers = new Set<Layer>([this.base]);
  readonly #controls = new Set<Control>();
  readonly #at = signal<Control | null>(null);
  readonly #used = signal(false);
  /** Where the one it was at last stands: it may be gone by now. */
  #last: { layer: Layer; rect: Rect } | null = null;
  #moving = false;
  #opened = 0;

  /** Whether a controller moves about, and not a pointer or the keyboard. */
  get used(): Accessor<boolean> {
    return this.#used;
  }

  use(used: boolean): void {
    if (this.#used() !== used) this.#used.set(used);
    if (!used && this.#at()?.layer === this.base) this.#at.set(null);
  }

  /** Adds a layer until its component is gone. */
  over(options: LayerOptions): Layer {
    const layer: Layer = { ...options, since: untracked(options.open) ? ++this.#opened : 0 };
    this.#layers.add(layer);
    cleanup(() => this.#layers.delete(layer));
    follow(layer.open, (open) => {
      if (open) layer.since = ++this.#opened;
    });
    return layer;
  }

  /** The layer that has the controller now. */
  top(): Layer {
    let top = this.base;
    for (const layer of this.#layers) if (layer.since >= top.since && layer.open()) top = layer;
    return top;
  }

  /** Adds a control until its component is gone. */
  add(reached: Reached, layer: Layer, aside: boolean) {
    const control: Control = { ...reached, layer, aside, view: null };
    this.#controls.add(control);
    cleanup(() => {
      this.#controls.delete(control);
      if (this.#at() === control) this.#at.set(null);
    });
    return {
      view: (view: ViewRef) => {
        control.view = view;
      },
      // Over the story the focus is where the pointer was last, and pressing would do that again.
      entered: () => {
        if (layer !== this.base && this.#at() !== control) this.#at.set(control);
      },
      left: () => {
        if (this.#at() === control) this.#at.set(null);
      },
      marked: () => this.#used() && this.#at() === control,
    };
  }

  /** Whether it is at a control. */
  get marks(): boolean {
    return this.#here() !== null;
  }

  /** Leaves the control it is at. */
  leave(): boolean {
    const here = this.#here();
    if (here === null) return false;
    this.#at.set(null);
    here.view?.blur();
    return true;
  }

  /** Presses the control it is at. */
  press(): boolean {
    const here = this.#here();
    if (here === null) return false;
    here.press?.();
    return true;
  }

  /** Goes to the next control in a direction; without one to start from, to the first there is. */
  async move(way: Way): Promise<void> {
    const here = this.#here();
    if (here?.slide !== undefined && (way === "left" || way === "right")) {
      here.slide(way === "right" ? 1 : -1);
      return;
    }
    if (this.#moving) return;
    this.#moving = true;
    try {
      await this.#go(way, here);
    } finally {
      this.#moving = false;
    }
  }

  async #go(way: Way, here: Control | null): Promise<void> {
    const layer = this.top();
    const placed: { control: Control; rect: Rect }[] = [];
    const measured = [...this.#controls].map(async (control) => {
      if (control.layer !== layer || !control.enabled()) return;
      const place = await control.view?.measure();
      if (!place) return;
      const { width, height } = place.bounds.size;
      if (width > 0 && height > 0) placed.push({ control, rect: { ...place.pagePosition, width, height } });
    });
    await Promise.all(measured);
    if (this.top() !== layer || this.#here() !== here) return;
    const leads = here === null && placed.some(({ control }) => control.leads);
    const last = this.#last?.layer === layer && !leads ? this.#last.rect : null;
    const from = placed.find(({ control }) => control === here)?.rect ?? last;
    const upright = way === "up" || way === "down";
    const others = placed.filter(({ control }) => control !== here && !(upright && here !== null && control.aside !== here.aside));
    const before = (a: (typeof others)[number], b: (typeof others)[number]) =>
      a.control.leads === b.control.leads ? a.rect.y < b.rect.y : a.control.leads === true;
    const first = () => others.reduce<number>((best, other, at) => (best < 0 || before(other, others[best]!) ? at : best), -1);
    const to = others[from === null ? first() : nearest(from, others.map(({ rect }) => rect), way)];
    if (to === undefined) {
      if (way === "down" || way === "up") layer.scroll?.(way === "down" ? 1 : -1);
      return;
    }
    this.#last = { layer, rect: to.rect };
    this.#at.set(to.control);
    to.control.marked?.();
    if (to.control.focus) to.control.focus();
    else to.control.view?.focus();
    to.control.view?.reveal({ vertical: "nearest", horizontal: "nearest" });
  }

  #here(): Control | null {
    const at = this.#at();
    return at !== null && at.layer === this.top() && at.enabled() ? at : null;
  }
}

export const ReachContext = context<Reach | null>(null);
export const LayerContext = context<Layer | null>(null);
/** Whether the controls within stand beside the rest. */
export const AsideContext = context(false);
