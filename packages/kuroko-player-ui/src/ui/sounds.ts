// The interface as it is heard: every control says when it is moved to and when it is pressed.

import { context } from "nsh";

import type { InterfaceSound } from "../runtime/protocol";

/** Makes a sound of the theme; `null` where it has none, and nothing needs to be listened to. */
export const SoundContext = context<((of: InterfaceSound) => void) | null>(null);

export interface ControlSounds {
  /** What the control's `nsh/base` element listens to: spread it there. */
  moved: { onMouseEnter?: () => void; onMouseLeave?: () => void; onFocusIn?: () => void };
  pressed: () => void;
}

/** The sounds of the control being made. One that is not `enabled` is silent under the pointer. */
export function useSounds(enabled: () => boolean = () => true): ControlSounds {
  const sound = SoundContext();
  if (sound === null) return { moved: {}, pressed() {} };
  // A press brings the focus to where the pointer has been for a while.
  let over = false;
  return {
    moved: {
      onMouseEnter() {
        over = true;
        if (enabled()) sound("move");
      },
      onMouseLeave() {
        over = false;
      },
      onFocusIn() {
        if (!over) sound("move");
      },
    },
    pressed: () => sound("press"),
  };
}
