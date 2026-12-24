// A line that is too long for its room, as with large text: it moves up as it is written, and what was shown at once
// waits for a press at each screenful.

import { cleanup, computed, signal, untracked } from "nsh";

import type { Player } from "../player";
import { motion } from "../theme";
import type { Typewriter } from "../typewriter";

export interface Reel {
  /** Tells how high the line is, whole. */
  measure: (height: number) => void;
  /** How far up it has moved. */
  passed: () => number;
  /** How much of it does not fit. */
  over: () => number;
  /** There is more of it below. */
  more: () => boolean;
}

/** How the words move up. */
export const REEL_MOTION = { transitionProperty: "transform", transitionDuration: motion.base, transitionTimingFunction: "ease-out" } as const;

/** `room` is how much of the line shows at once, `step` how high one row of it is. */
export function useReel(player: Player, { room, step }: { room: () => number; step: () => number }): Reel {
  const height = signal(0);
  /** How far the player turned which line. */
  const turned = signal<{ line: Typewriter; to: number } | null>(null);
  // Rounding must not make a row of one point.
  const over = () => (height() - room() > 1 ? height() - room() : 0);
  /** Whole rows, so that none is cut through where something under them, such as a second language, is as high as part of one. */
  const end = () => Math.ceil(over() / step() - 0.01) * step();
  const passed = computed(() => {
    const beyond = end();
    if (beyond === 0) return 0;
    const line = player.line();
    // A menu answers a line that was read to its end.
    if (line === null) return beyond;
    const written = line.written();
    const reached = written === 0 ? 0 : (written / line.units.length) * height() + step() - room();
    const last = turned();
    const to = Math.max(Math.ceil(reached / step()) * step(), last?.line === line ? last.to : 0);
    return Math.min(beyond, Math.max(0, to));
  });
  const more = () => passed() < end();
  const turn = () => {
    const line = player.line();
    if (line === null || !more()) return false;
    turned.set({ line, to: passed() + room() - step() });
    return true;
  };
  cleanup(player.addReel(() => untracked(turn)));
  return { measure: height.set, passed, over, more };
}
