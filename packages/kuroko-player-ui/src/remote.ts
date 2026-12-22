// The line to Kuroko Studio: a player it started as a program hears it over
// `KurokoLink`, one in a view of another app over the host channel.

import { host } from "nsh";
import { Application } from "nsh/desktop";
import { KurokoLink } from "kuroko/runtime";

import type { Player } from "./player";
import { COMMAND_EVENT, REPORT_EVENT, type Session } from "./runtime/protocol";

export interface Remote {
  /** Tells the Studio which beat is shown. */
  report: () => void;
  /** Does what the Studio asks `player` for. */
  follow: (player: Player) => void;
}

/** The line to the Studio, silent where there is none. */
export function studio(session: Session): Remote {
  const link = KurokoLink.open();
  return {
    report() {
      if (link) link.report(session.report());
      else if (host.available()) host.post(REPORT_EVENT, session.report());
    },
    follow(player) {
      if (link) void listen(link, player);
      else host.on<unknown>(COMMAND_EVENT, (command) => player.remote(command));
    },
  };
}

async function listen(link: KurokoLink, player: Player): Promise<void> {
  for (;;) {
    const command = await link.next();
    if (command === null) break;
    player.remote(command);
  }
  // The Studio hung up: it wants this game to close.
  await player.flush();
  Application.quit();
}
