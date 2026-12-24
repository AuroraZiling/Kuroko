// What a controller does in the player.

import { type Accessor, context, signal } from "nsh";

import { DOES } from "../actions";
import type { Player } from "../player";
import { motion } from "../theme";
import { Reach, type Way } from "../ui/reach";
import { buttonOf, type PadButton, type PadEvent, type PadFamily, roles } from "./buttons";

const WAYS: ReadonlySet<PadButton> = new Set(["up", "down", "left", "right"]);
/** Who presses through the lines does not choose by that: a menu is told of after a pause this long. */
const PAUSE_MS = 600;

/** The controller of one player: the one that was used last. */
export class Pad {
  readonly reach = new Reach();
  readonly #player: Player;
  readonly #family = signal<PadFamily>("xbox");
  #take: ((button: PadButton) => void) | null = null;
  #chosenAt = 0;

  constructor(player: Player) {
    this.#player = player;
  }

  /** Whose signs are on it. */
  get family(): Accessor<PadFamily> {
    return this.#family;
  }

  /** Whether it is what the player has in their hands, and not a mouse or a keyboard. */
  get used(): Accessor<boolean> {
    return this.reach.used;
  }

  /** Gives the next button to `take` in the place of what it does; `null` for no more. */
  take(take: ((button: PadButton) => void) | null): void {
    this.#take = take;
  }

  hear(event: PadEvent): void {
    if (event.type === "lost") {
      if (this.used()) this.#player.controllerLost();
      this.reach.use(false);
    }
    if (event.type !== "down") return;
    const { button, repeat, family } = event;
    if (this.#family() !== family) this.#family.set(family);
    this.#player.controllerFound();
    this.reach.use(true);
    if (this.#take !== null) {
      if (!repeat) this.#take(button);
      return;
    }
    if (WAYS.has(button)) void this.reach.move(button as Way);
    else this.#press(button, repeat);
  }

  #press(button: PadButton, repeat: boolean): void {
    const { choose, back } = roles(this.#family());
    const player = this.#player;
    const layer = this.reach.top();
    const over = layer !== this.reach.base;
    if (button === choose) {
      if (!repeat) this.#choose(over);
    } else if (button === back) {
      if (repeat) return;
      if (layer.close !== undefined) layer.close();
      else if (this.reach.leave()) return;
      else if (player.hidden()) player.toggleHidden();
      else if (player.screen() === "story") player.rollback(1);
    } else if (button === "start") {
      if (repeat) return;
      if (player.page() !== null) player.closePage();
      else if (player.screen() !== "story") this.#choose(over);
      else if (!player.covered()) player.openMenu();
    } else if (layer.turn !== undefined && (button === "left_shoulder" || button === "right_shoulder")) {
      layer.turn(button === "right_shoulder" ? 1 : -1);
    } else {
      const inStory = player.screen() === "story" && !player.covered();
      const calls = player.view()?.beat.type === "call";
      const entry = player.keys().find(({ action }) => buttonOf(player.preferences(), action) === button);
      const works = entry?.always || (inStory && (!calls || entry?.anywhere));
      if (entry !== undefined && works && (!repeat || entry.repeat)) DOES[entry.action](player);
    }
  }

  #choose(over: boolean): void {
    const { reach } = this;
    const player = this.#player;
    const rested = performance.now() - this.#chosenAt > PAUSE_MS;
    this.#chosenAt = performance.now();
    if (reach.marks) {
      reach.press();
      // An action beside the story is done with: the next press reads on.
      if (!over && player.screen() === "story") reach.leave();
      return;
    }
    if (over || player.screen() !== "story") return void reach.move("down");
    player.press();
    const asked = () => {
      const type = player.view()?.beat.type;
      return (type === "choice" || type === "ended") && !player.hidden() && !player.covered();
    };
    // What can be chosen has to be there first.
    if (rested) setTimeout(() => asked() && !reach.marks && void reach.move("down"), motion.base);
  }
}

/** The controller of the player around a component; `null` where there is none, as in a picture of it. */
export const PadContext = context<Pad | null>(null);

