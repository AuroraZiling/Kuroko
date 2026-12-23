// The drawer of what is wrong and what is missing: opened by the rail, by its keys and by whoever says that there is
// something in it.

import { problemsOf } from "../script/Problems";
import { remember, settings } from "../settings";
import type { ChecksPart, Studio } from "../studio";

/** What there is to look at: what is wrong, or else what is missing. */
const worth = (studio: Studio): ChecksPart =>
  problemsOf(studio).length === 0 && studio.snapshot().unresolved.length > 0 ? "missing" : "problems";

export function openChecks(studio: Studio, part = worth(studio)): void {
  studio.checks.set(part);
  remember({ problems: true });
}

export function toggleChecks(studio: Studio): void {
  if (settings().problems) remember({ problems: false });
  else openChecks(studio);
}
