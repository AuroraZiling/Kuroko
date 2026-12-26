// What Studio says once on a computer, in the moment it is of use: how to do what the writer is doing with less.

import { remember, settings } from "../settings";
import { type Notice, say } from "../ui";

/** Gives a hint, unless it was given before. The writer sends it away, or it goes by itself. */
export function once(name: string, notice: Notice): void {
  const { hinted } = settings();
  if (hinted.includes(name)) return;
  remember({ hinted: [...hinted, name] });
  say(notice);
}
