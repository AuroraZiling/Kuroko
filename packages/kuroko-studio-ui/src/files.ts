import { exists, readdir } from "fs/promises";
import { homedir } from "os";
import { fileURLToPath } from "url";
import { StudioDialogs } from "kuroko/studio";

import type { AssetKind } from "./native/types";
import { complain } from "./ui";
import { t } from "./words";

/** Opens one of the system's dialogs; `null` when the writer thinks better of it. */
async function ask(dialog: Promise<string | null>): Promise<string | null> {
  try {
    return await dialog;
  } catch (error) {
    complain(t("The dialog did not open"), error);
    return null;
  }
}

/** Asks for a folder. */
export const pickFolder = (title: string, button: string, from: string | null = null): Promise<string | null> =>
  ask(StudioDialogs.folder(title, button, from));

/** What the dialog calls the files of a kind. */
function called(kind: AssetKind): string {
  switch (kind) {
    case "bg":
    case "cg":
    case "sprite":
    case "face":
    case "prop":
    case "mask":
    case "ui":
      return t("Pictures");
    case "font":
      return t("Fonts");
    case "video":
      return t("Videos");
    case "effect":
    case "transition":
      return t("Programs in WGSL");
    case "particle":
      return t("Kinds of weather");
    case "model":
      return t("Models");
    default:
      return t("Sounds");
  }
}

/** Asks for a file that can be an asset of `kind`. */
export const pickAsset = (kind: AssetKind): Promise<string | null> =>
  ask(StudioDialogs.asset(kind, t("Import a file"), t("Import"), called(kind)));

/** Asks for a text for the notes. */
export const pickText = (): Promise<string | null> => ask(StudioDialogs.text(t("Take in a text"), t("Take in"), t("Texts")));

/** Asks for a translation that came back from somebody. */
export const pickExchanged = (): Promise<string | null> =>
  ask(StudioDialogs.open(t("Take in a translation"), t("Take in"), t("Tables and PO files"), ["csv", "tsv", "po"]));

/** Asks for a model that a character is played with. */
export const pickModel = (): Promise<string | null> =>
  ask(StudioDialogs.open(t("Choose a model"), t("Take in"), t("Models"), ["inp", "inx", "json", "skel"]));

/** Asks for a drawing with layers. */
export const pickDrawing = (): Promise<string | null> =>
  ask(StudioDialogs.open(t("Choose a PSD file"), t("Take in"), t("PSD files"), ["psd", "psb"]));

/** Asks where to write the file `name`. */
export const pickPlace = (title: string, name: string): Promise<string | null> => ask(StudioDialogs.save(title, name));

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

/** What the script calls a picture, after a word or a file's name, as the tools make names out of free text. */
export function keyFor(text: string): string {
  const key = text.trim().toLowerCase().replace(/[^\p{Alphabetic}\p{N}-]+/gu, "_");
  return key.replace(/^_+|_+$/g, "");
}

/** What a name that is typed comes to, among those there are already. */
export interface Naming {
  /** How scripts write it. */
  key: string;
  /** The one it would be the same as, as that is written. */
  there: string | null;
  /** Why it cannot be had: there is nothing yet, no letter that could be in it, or something with that name. */
  trouble: "empty" | "none" | "taken" | null;
}

/** `own` is what is given another name: that one is no trouble. */
export function naming(text: string, known: readonly string[], own?: string): Naming {
  const key = keyFor(text);
  const there = known.find((name) => name !== own && (name === key || keyFor(name) === key)) ?? null;
  return { key, there, trouble: text.trim() === "" ? "empty" : key === "" ? "none" : there !== null ? "taken" : null };
}
