import { expect, test } from "nsh/test";

import { nativeAddresses, webAddresses } from "../src/runtime/addresses";
import type { Session } from "../src/runtime/protocol";

/** A game whose pictures `a`, `b` and `c` are in an archive, four bytes each. */
function session(read: string[]): Session {
  return {
    address: (path: string) => (path.endsWith(".mp4") ? `file:///game/${path}` : `file:///game/assets.pack#${path}`),
    packed(path: string) {
      if (path.includes("gone")) throw new Error(`\`${path}\`: not found`);
      read.push(path);
      return new Uint8Array(4);
    },
  } as unknown as Session;
}

test("a view gets an address of its own for a packed picture", async () => {
  const read: string[] = [];
  const files = nativeAddresses(session(read), 8);
  expect(files.file("assets/a.png")).toBe("file:///game/assets.pack#assets/a.png");
  expect(files.url("assets/film.mp4")).toBe("file:///game/assets/film.mp4");
  const a = files.url("assets/a.png");
  expect(a.startsWith("blob:")).toBe(true);
  expect((await (await fetch(a)).blob()).type).toBe("image/png");
  // It is read once, until others need the room.
  files.url("assets/b.png");
  expect(files.url("assets/a.png")).toBe(a);
  files.url("assets/c.png");
  expect(files.url("assets/a.png")).toBe(a);
  expect(read).toEqual(["assets/a.png", "assets/b.png", "assets/c.png"]);
  files.url("assets/b.png");
  expect(read.length).toBe(4);
  // One that cannot be read shows nothing, and breaks nothing.
  expect(files.url("assets/gone.png")).toBe("file:///game/assets.pack#assets/gone.png");
});

test("a page has its files in a folder", () => {
  const files = webAddresses({ address: () => "assets/a%20b.webp" } as unknown as Session, "game");
  expect(files.url("assets/a b.png")).toBe("game/assets/a%20b.webp");
});
