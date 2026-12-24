// Files the player gives to the game, and gets from it.

import { Picker, platform } from "nsh";
import { FileDialog } from "nsh/desktop";

import { HAS_WINDOWS } from "./system";

/** The largest file read: a device keeps less than that. */
const LARGEST = 16 * 1024 * 1024;


/** Whether the player can be given a file here. NSH has a save dialog on desktops only; a phone has none at all. */
export const CAN_SAVE = platform.os === "web" || HAS_WINDOWS;

/** Has the player keep `text` as a file, with this name to begin with. `false` when they do not want to. */
export async function saveFile(name: string, text: string): Promise<boolean> {
  if (platform.os === "web") {
    download(name, text);
    return true;
  }
  const path = await FileDialog.saveFile({ fileName: name, filters: [{ name: "JSON", extensions: ["json"] }] });
  if (path === null) return false;
  const { writeFile } = await import("fs/promises");
  await writeFile(path, text);
  return true;
}

/** The text of a file the player picks; `null` when they pick none. */
export async function openFile(): Promise<string | null> {
  const [picked] = await Picker.pickFiles({ filters: [{ name: "JSON", extensions: ["json"] }], maxSize: LARGEST });
  if (picked === undefined) return null;
  // One that is too large is nothing the game wrote: an empty text says the same.
  return picked.file === null ? "" : await picked.file.text();
}

/** The little of a page that a download takes. The app runs in a frame of its own; the page around it is the browser's. */
interface Page {
  document: {
    createElement(tag: "a"): { href: string; download: string; click(): void };
  };
}

function download(name: string, text: string): void {
  const own = globalThis as unknown as { parent?: Page } & Page;
  const link = (own.parent ?? own).document.createElement("a");
  link.href = `data:application/json;charset=utf-8,${encodeURIComponent(text)}`;
  link.download = name;
  link.click();
}
