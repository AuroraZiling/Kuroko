import { cleanup, type Accessor, signal } from "nsh";

import type { Easing } from "nsh";

/** The easing a script names. `spring` is a spring of its own. */
export const EASINGS: Readonly<Record<string, Easing>> = {
  linear: "linear",
  ease: "ease",
  ease_in: "easeIn",
  ease_out: "easeOut",
  ease_in_out: "easeInOut",
};

/**
 * A number that glides to what it is told, for values the native animation graph cannot drive. Made while a component
 * renders; it stops with the component.
 */
export function glide(start: number): { value: Accessor<number>; to: (target: number, ms: number) => void } {
  const value = signal(start);
  let request: number | undefined;
  const stop = () => cancelAnimationFrame(request);
  cleanup(stop);
  return {
    value,
    to(target, ms) {
      stop();
      const from = value();
      if (ms <= 0 || from === target) {
        value.set(target);
        return;
      }
      const began = performance.now();
      const step = () => {
        const progress = Math.min(1, (performance.now() - began) / ms);
        value.set(progress === 1 ? target : from + (target - from) * progress * (2 - progress));
        if (progress < 1) request = requestAnimationFrame(step);
      };
      request = requestAnimationFrame(step);
    },
  };
}
