import { exists, readdir } from "fs/promises";
import { homedir } from "os";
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

/** Where a file of this computer is loaded from. */
export function urlOf(path: string): string {
  const parts = path.replaceAll("\\", "/").split("/");
  // What names a drive stays as it is.
  const url = parts.map((part, index) => (index === 0 ? part : encodeURIComponent(part))).join("/");
  return `file://${url.startsWith("/") ? "" : "/"}${url}`;
}

/** Where games are kept while the writer has chosen no place. */
export async function usualPlace(): Promise<string> {
  const home = homedir().replaceAll("\\", "/");
  const documents = `${home}/Documents`;
  return (await exists(documents).catch(() => false)) ? documents : home;
}

/** Whether there is something at `path` that a new game would not go beside. */
export async function taken(path: string): Promise<boolean> {
  try {
    return (await readdir(path)).length > 0;
  } catch {
    return exists(path).catch(() => false);
  }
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
