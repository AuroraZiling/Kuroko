// What every control shares: it is heard as it is moved to and pressed, and a controller can reach it.

import { context, type ViewRef } from "nsh";

import { follow } from "../follow";
import type { InterfaceSound } from "../runtime/protocol";
import { VoicingContext } from "../voicing/voicing";
import { FrameContext } from "./frame";
import { AsideContext, LayerContext, type Reached, ReachContext } from "./reach";

/** Makes a sound of the theme; `null` where it has none, and nothing needs to be listened to. */
export const SoundContext = context<((of: InterfaceSound) => void) | null>(null);

export interface ControlOptions extends Partial<Omit<Reached, "press">> {
  /** What it is, for who has it read aloud. */
  label: () => string;
  /** The language of the label, where that is the story's and not the menus'. */
  language?: () => string;
  /** Its value, or whether it is on: read again as it changes. */
  state?: () => string;
  /** More about it. */
  hint?: () => string | null | undefined;
  /** Its press is heard as something else. */
  silent?: boolean;
  /** Also gets its view. */
  ref?: (view: ViewRef) => void;
}

export interface Control {
  /** What the control's `nsh/base` element listens to: spread it there. */
  moved: {
    ref?: (view: ViewRef) => void;
    onMouseEnter?: () => void;
    onMouseLeave?: () => void;
    onFocusIn?: () => void;
    onFocusOut?: () => void;
  };
  /** What a press does, with its sound. */
  press: () => void;
  /** The classes of the ring around the control a controller is at: one that a pointer went to last shows none by itself. */
  ring: () => string;
}

/** How long the pointer rests on what is read aloud. */
const RESTS_MS = 250;
const RING = "outline-2 outline-offset-2 outline-ring";

/** The control being made, which does `run` when it is pressed. One that is not `enabled` is silent under the pointer. */
export function useControl(run: () => void, options: ControlOptions): Control {
  const sound = SoundContext();
  const reach = ReachContext();
  const picture = FrameContext()().picture;
  const voicing = picture ? null : VoicingContext();
  const enabled = options.enabled ?? (() => true);
  const press = () => {
    if (!options.silent) sound?.("press");
    run();
  };
  /** Whether the player is at it. */
  let here = false;
  const read = () => {
    here = true;
    if (voicing?.on()) voicing.at([options.label(), options.state?.(), options.hint?.()].filter(Boolean).join(". "), options.language?.());
  };
  const { state } = options;
  if (voicing?.there && state !== undefined) follow(state, (state) => here && voicing.at(state, options.language?.()));
  const reached = picture
    ? undefined
    : reach?.add({ enabled, press, marked: read, slide: options.slide, leads: options.leads, focus: options.focus }, LayerContext() ?? reach.base, AsideContext());
  // A press brings the focus to where the pointer has been for a while.
  let over = false;
  const ref = (view: ViewRef) => {
    options.ref?.(view);
    reached?.view(view);
  };
  let rests: number | undefined;
  if (sound === null && reached === undefined) return { moved: options.ref ? { ref } : {}, press, ring: () => "" };
  return {
    moved: {
      ref,
      onMouseEnter() {
        over = true;
        if (enabled()) sound?.("move");
        // Not what the pointer only passes.
        rests = setTimeout(read, RESTS_MS);
      },
      onMouseLeave() {
        over = here = false;
        clearTimeout(rests);
      },
      onFocusIn() {
        if (!over) {
          sound?.("move");
          read();
        }
        reached?.entered();
      },
      onFocusOut() {
        here = false;
        reached?.left();
      },
    },
    press,
    ring: () => (reached?.marked() ? RING : ""),
  };
}
