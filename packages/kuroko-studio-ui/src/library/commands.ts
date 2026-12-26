// What can be done with a file of the game. Every list, page and chooser has the same commands for it, by the same names.

import { Clipboard } from "nsh";
import { revealPath } from "nsh/desktop";

import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { type Commands, complain, say } from "../ui";
import { t } from "../words";
import { bring } from "./Files";
import { HEARD, hear } from "./hearing";
import type { Item } from "./items";
import { type Entry, idOf, usesOf } from "./shown";

/** What can be tried on the stage before it is there. */
const STAGED = ["bg", "cg", "prop"];

/** Shows a file in the file manager. */
export function reveal(studio: Studio, file: string): void {
  revealPath(`${studio.snapshot().folder}/${file}`).catch((error: unknown) => complain(t("It was not shown"), error));
}

/** Puts words on the clipboard, and says so. */
export function copy(words: string, title: string): void {
  Clipboard.writeText(words).then(
    () => say({ kind: "done", title, detail: words }),
    (error: unknown) => complain(t("It was not copied"), error),
  );
}

/** Shows the thing by itself: a picture large, a sound in the player at the foot of the list. */
export function preview(studio: Studio, item: Item, among?: () => readonly Item[]): void {
  if (HEARD.includes(item.kind) && hear(studio, item, { among })) return;
  studio.viewer.show(item, among);
}

/** Where it would go, and the command that puts it there. */
function putting(studio: Studio, item: Item): Commands {
  const aim = studio.hand.aim(item);
  return [
    {
      label: aim.does === "replace" ? t("Replace this one") : t("Insert here"),
      about: aim.says,
      icon: aim.does === "replace" ? "restart" : "plus",
      keys: "enter",
      disabled: aim.does === "nothing",
      run: () => studio.hand.put(item),
    },
  ];
}

/** What can be done with a file of a list; `among` are those around it, to look through. */
export function commandsFor(studio: Studio, entry: Entry, among?: () => readonly Item[]): Commands {
  const { kind, key, file, missing } = entry;
  const { library } = studio;
  const item: Item = { kind, key };
  const id = idOf(entry);
  const uses = usesOf(entry);
  const pinned = library.pinned(id);
  const heard = HEARD.includes(kind);
  return [
    heard && file !== null
      ? {
          label: studio.listener.heard() === file ? t("Stop") : t("Listen"),
          icon: studio.listener.heard() === file ? "stop" : "play",
          keys: "space",
          run: () => preview(studio, item, among),
        }
      : { label: t("Preview"), icon: "eye", keys: "space", run: () => preview(studio, item, among) },
    ...(STAGED.includes(kind) ? [{ label: t("Preview on the stage"), icon: "screen" as const, run: () => studio.viewer.show(item, among, "staged") }] : []),
    null,
    ...putting(studio, item),
    null,
    {
      label: uses === 0 ? t("Used nowhere") : t("Find where it is used (%{count})", { count: uses }),
      icon: "search",
      disabled: uses === 0,
      run: () => library.asked.set({ what: "uses", entries: [entry] }),
    },
    { label: pinned ? t("No longer pinned") : t("Pin it"), icon: "pin", run: () => library.pin([id], !pinned) },
    ...(file === null
      ? []
      : [
          { label: t("Show its file"), icon: "folder" as const, run: () => reveal(studio, file) },
          { label: t("Copy its name"), icon: "label" as const, run: () => copy(key, t("The name is on the clipboard")) },
          { label: t("Copy its path"), icon: "paragraph" as const, run: () => copy(file, t("The path is on the clipboard")) },
        ]),
    null,
    { label: missing === null ? t("Replace its file…") : t("Import its file…"), icon: "export", run: () => void bring(studio, kind, key) },
    ...(file === null
      ? []
      : [
          { label: t("Rename…"), icon: "comment" as const, run: () => library.asked.set({ what: "rename", entries: [entry] }) },
          { label: t("Remove…"), icon: "trash" as const, danger: true, run: () => library.asked.set({ what: "remove", entries: [entry] }) },
        ]),
  ];
}

/** Everything somebody's card has a face for, to look through. */
export const facesOf = (card: CharacterCard): Item[] => Object.keys(card.expressions).map((expression) => ({ kind: "character", key: card.id, expression }));

/** What can be done with a face of somebody: what a file has, but for what their card decides. */
export function commandsForFace(studio: Studio, card: CharacterCard, expression: string): Commands {
  const item: Item = { kind: "character", key: card.id, expression };
  const key = `${card.id}/${expression}`;
  const among = () => facesOf(studio.character(card.id) ?? card);
  const file = card.sprites[expression]?.layers.at(-1);
  return [
    { label: t("Preview"), icon: "eye", keys: "space", run: () => studio.viewer.show(item, among) },
    { label: t("Preview on the stage"), icon: "screen", run: () => studio.viewer.show(item, among, "staged") },
    null,
    ...putting(studio, item),
    null,
    {
      label: t("Find where it is used"),
      icon: "search",
      run: () => studio.library.asked.set({ what: "uses", entries: [{ kind: "sprite", key, file: file ?? null, missing: null }] }),
    },
    ...(file === undefined
      ? []
      : [
          { label: t("Show its file"), icon: "folder" as const, run: () => reveal(studio, file) },
          { label: t("Copy its name"), icon: "label" as const, run: () => copy(expression, t("The name is on the clipboard")) },
          { label: t("Copy its path"), icon: "paragraph" as const, run: () => copy(file, t("The path is on the clipboard")) },
        ]),
    { label: t("Open %{name}'s card", { name: card.name }), icon: "person", run: () => studio.openPerson(card.id) },
  ];
}

/** What can be done with several at once. */
export function commandsForAll(studio: Studio, entries: readonly Entry[]): Commands {
  const { library } = studio;
  const ids = entries.map(idOf);
  const pinned = ids.every((id) => library.pinned(id));
  const drawn = entries.filter(({ file }) => file !== null);
  return [
    { label: pinned ? t("No longer pinned") : t("Pin them"), icon: "pin", run: () => library.pin(ids, !pinned) },
    { label: t("Copy their names"), icon: "label", run: () => copy(entries.map(({ key }) => key).join("\n"), t("The names are on the clipboard")) },
    null,
    { label: t("Remove them…"), icon: "trash", danger: true, disabled: drawn.length === 0, run: () => library.asked.set({ what: "remove", entries: drawn }) },
  ];
}
