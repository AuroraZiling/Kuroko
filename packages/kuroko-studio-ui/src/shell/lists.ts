// The lists between the rail and the page: which sections have one, and whether it is open.

import { remember, settings } from "../settings";
import type { Section, Studio } from "../studio";

/** Whether a list is open until the writer chooses; the other sections have none. The first look is at the stage. */
const OPEN: { readonly [section in Section]?: boolean } = {
  scenes: false,
  cast: true,
  pictures: true,
  sound: true,
  notes: true,
  variables: true,
  languages: true,
};

/** Whether `section` has a list that is open. */
export function listed(section: Section): boolean {
  return settings().lists[section] ?? OPEN[section] ?? false;
}

/** Opens or closes the list of the section in view. */
export function toggleList(studio: Studio): void {
  const section = studio.section();
  if (studio.view() !== "write" || OPEN[section] === undefined) return;
  remember({ lists: { ...settings().lists, [section]: !listed(section) } });
}
