// The music room on the system's media controls.

import { MediaSession } from "nsh";

import type { Piece } from "./runtime/protocol";

/** Shows what plays, or takes it away with `null`. `end` hears the controls. */
export function showPiece(piece: Piece | null, game: string, end: () => void): void {
  try {
    for (const action of ["pause", "stop"] as const) MediaSession.setActionHandler(action, piece && end);
    MediaSession.metadata = piece && { title: piece.title, artist: piece.composer ?? undefined, album: game };
    MediaSession.playbackState = piece === null ? "none" : "playing";
  } catch (error) {
    // An app around the player may not have allowed it. The music plays all the same.
    console.warn("the system does not show the music:", error);
  }
}
