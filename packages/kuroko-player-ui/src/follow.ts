import { cleanup, effect, untracked } from "nsh";

/**
 * Runs `run` after each change of `read`, for as long as the component around it lives. Unlike an effect, `run` is
 * outside the graph's own run: it may write signals, and what it makes is not taken away at the next change.
 */
export function follow<T>(read: () => T, run: (value: T) => void): void {
  let last = untracked(read);
  let alive = true;
  cleanup(() => {
    alive = false;
  });
  effect(() => {
    const value = read();
    if (Object.is(value, last)) return;
    last = value;
    queueMicrotask(() => {
      if (alive) run(value);
    });
  });
}
