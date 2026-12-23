import { fileURLToPath } from "url";
import { StudioDialogs } from "kuroko/studio";

import type { AssetKind } from "./native/types";
import { complain } from "./ui";

/** Asks for a folder; `null` when the writer thinks better of it. */
export async function pickFolder(title: string, button: string, from: string | null = null): Promise<string | null> {
  try {
    return await StudioDialogs.folder(title, button, from);
  } catch (error) {
    complain("The folder dialog did not open", error);
    return null;
  }
}

/** Asks for a file that can be an asset of `kind`. */
export async function pickAsset(kind: AssetKind): Promise<string | null> {
  try {
    return await StudioDialogs.asset(kind);
  } catch (error) {
    complain("The file dialog did not open", error);
    return null;
  }
}

/** Asks for a text for the notes. */
export async function pickText(): Promise<string | null> {
  try {
    return await StudioDialogs.text();
  } catch (error) {
    complain("The file dialog did not open", error);
    return null;
  }
}

/** The files of a drop out of the file manager. */
export function droppedFiles(uris: readonly string[]): string[] {
  return uris.filter((uri) => uri.startsWith("file:")).map((uri) => fileURLToPath(uri));
}

/** The folder a path is in, and its own name. */
export function split(path: string): { folder: string; name: string } {
  const at = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return { folder: path.slice(0, Math.max(at, 0)), name: path.slice(at + 1) };
}

/** What the script calls a picture, after a word or a file's name. */
export function keyFor(text: string): string {
  const key = text.trim().toLowerCase().replace(/[^\p{L}\p{N}.-]+/gu, "_");
  return key.replace(/^_+|_+$/g, "");
}
