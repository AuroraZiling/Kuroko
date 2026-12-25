// What is wrong with the game and what it lacks, below the panes: opened by the status bar, by its keys and by whoever
// says that there is something in it.

import { problemsOf } from "../script/Problems";
import type { ChecksPart, Studio } from "../studio";

/** What there is to look at: what is wrong, or else what is missing. */
const worth = (studio: Studio): ChecksPart =>
  problemsOf(studio).length === 0 && studio.snapshot().unresolved.length > 0 ? "missing" : "problems";

export function openChecks(studio: Studio, part = worth(studio)): void {
  studio.checks.set(part);
  studio.checking.set(true);
}

/** Opens a part of the checks, or closes them where it is open already. */
export function toggleChecks(studio: Studio, part?: ChecksPart): void {
  if (studio.checking() && (part === undefined || part === studio.checks())) studio.checking.set(false);
  else openChecks(studio, part);
}
