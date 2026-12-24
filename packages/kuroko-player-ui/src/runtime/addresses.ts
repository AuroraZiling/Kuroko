// Where the files of a game are, for those who show them.

import type { Session } from "./protocol";

/** How many bytes of pictures out of an archive are held for views at once. */
const HELD_BYTES = 64 * 1024 * 1024;

const TYPES: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  webp: "image/webp",
};

export interface Addresses {
  /** For views. */
  url(path: string): string;
  /** For the stage on the graphics card, which reads archives itself. */
  file(path: string): string;
}

/** On the web files lie next to the page, in the folder `game`. */
export function webAddresses(session: Session, game: string): Addresses {
  const url = (path: string) => `${game}/${session.address(path)}`;
  return { url, file: url };
}

/**
 * Views take the address of a file, not of one in an archive: they get one for its bytes. Those asked for longest ago
 * are let go of; a view that has them shows them all the same.
 */
export function nativeAddresses(session: Session, budget = HELD_BYTES): Addresses {
  const held = new Map<string, { url: string; bytes: number }>();
  let bytes = 0;
  const file = (path: string) => session.address(path);
  const url = (path: string): string => {
    const address = file(path);
    if (!address.includes("#")) return address;
    let picture = held.get(path);
    held.delete(path);
    if (picture === undefined) {
      try {
        const content = session.packed(path);
        const type = TYPES[address.replace(/^.*\./, "").toLowerCase()] ?? "";
        picture = { url: URL.createObjectURL(new Blob([content], { type })), bytes: content.byteLength };
        bytes += picture.bytes;
      } catch (error) {
        console.warn(error instanceof Error ? error.message : String(error));
        return address;
      }
    }
    for (const [other, { url, bytes: size }] of held) {
      if (bytes <= budget) break;
      URL.revokeObjectURL(url);
      held.delete(other);
      bytes -= size;
    }
    held.set(path, picture);
    return picture.url;
  };
  return { url, file };
}
