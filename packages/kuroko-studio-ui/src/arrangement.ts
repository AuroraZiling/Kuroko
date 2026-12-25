// How Write shares the window between the page, the stage and the drawer.

import { untracked } from "nsh";

import { remember, settings } from "./settings";
import { tall } from "./shell/room";
import type { Studio } from "./studio";

/** `writing`: the page has the most room. `rehearsal`: the stage has. `focus`: the page is alone. */
export type Arrangement = "writing" | "rehearsal" | "focus";

export const arrangement = (studio: Studio): Arrangement => (studio.alone() ? "focus" : settings().theater ? "rehearsal" : "writing");

/** Arranges Write. What the page is alone over is not forgotten: it is there again with any other arrangement. */
export function arrange(studio: Studio, to: Arrangement): void {
  if (to !== "focus" && settings().theater !== (to === "rehearsal")) remember({ theater: to === "rehearsal" });
  studio.alone.set(to === "focus");
}

/** Leaves the page alone, or brings back what was beside it. */
export const toggleFocus = (studio: Studio) => studio.alone.update((alone) => !alone);

/** Whether the drawer stands beside the script. */
export const drawerOpen = (studio: Studio): boolean => studio.view() === "write" && settings().drawer && !studio.alone();

/** Opens the drawer or closes it. The page is no longer alone with it. */
export function toggleDrawer(studio: Studio): void {
  const open = drawerOpen(studio);
  studio.alone.set(false);
  remember({ drawer: !open });
}

/**
 * Whether the stage is meant to be there: beside the script, or over what is gone through in a language. The two are
 * apart, and in a low window the second is only there once it is asked for.
 */
export function stageOpen(studio: Studio): boolean {
  if (studio.view() === "write") return !studio.alone() && (settings().theater || settings().stage);
  return tall() ? settings().preview : studio.peeking();
}

/** Shows the stage or hides it. A rehearsal without its stage is writing. */
export function toggleStage(studio: Studio): void {
  const open = stageOpen(studio);
  if (studio.view() !== "write") return tall() ? remember({ preview: !open }) : studio.peeking.set(!open);
  if (open) return remember({ stage: false, theater: false });
  studio.alone.set(false);
  remember({ stage: true });
}

/** The stage is needed: something is shown on it. */
export function openStage(studio: Studio): void {
  untracked(() => {
    if (stageOpen(studio)) return;
    if (studio.view() !== "write") return toggleStage(studio);
    studio.alone.set(false);
    if (!stageOpen(studio)) remember({ stage: true });
  });
}
