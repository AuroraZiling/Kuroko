// Newer versions of the game, from where its author puts them. The shell asks the player, fetches what changed, checks
// the author's signature, and starts the new version.

import { platform } from "nsh";
import { checkForUpdate, promptForUpdate } from "nsh/updater";

import type { Player } from "./player";

/** Whether this game can become a newer version of itself: one on a page is always the newest. */
export const canUpdate = (player: Player): boolean => platform.desktop && player.game().updates;

/** Looks for a newer version. A `quiet` look says nothing unless there is one. */
export async function checkForUpdates(player: Player, quiet = false): Promise<void> {
  if (!canUpdate(player)) return;
  // An update replaces all there is beside the program, extra content included. What goes wrong here, the prompt says.
  const update = await checkForUpdate().catch(() => null);
  if (update !== null && !(await player.keepPacks())) return;
  await promptForUpdate({ quiet, locale: player.game().language });
}
