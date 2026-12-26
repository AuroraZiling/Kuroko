// What can be done with a file of the game. Every list, page and chooser has the same commands for it, by the same names.

import { Clipboard } from "nsh";
import { revealPath } from "nsh/desktop";

import type { Studio } from "../studio";
import { type Commands, complain, say } from "../ui";
import { t } from "../words";
import { bring } from "./Files";
import { HEARD, hear } from "./hearing";
import type { Item } from "./items";
import { type Entry, idOf } from "./shown";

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
  const pinned = library.pinned(id);
  const heard = HEARD.includes(kind);
  return [
    ...(heard && file !== null
      ? [
          {
            label: studio.listener.heard() === file ? t("Stop") : t("Listen"),
            icon: studio.listener.heard() === file ? ("stop" as const) : ("play" as const),
            keys: "space" as const,
            run: () => void hear(studio, item, { among }),
          },
          null,
        ]
      : []),
    ...putting(studio, item),
    null,
    ...(missing === null
      ? []
      : [{ label: t("Show where it is used"), icon: "scene" as const, disabled: missing.file === null, run: () => studio.go(missing.file!, { line: missing.line, column: 0 }) }]),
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
  ];
}

/** What can be done with several at once. */
export function commandsForAll(studio: Studio, entries: readonly Entry[]): Commands {
  const { library } = studio;
  const ids = entries.map(idOf);
  const pinned = ids.every((id) => library.pinned(id));
  return [
    { label: pinned ? t("No longer pinned") : t("Pin them"), icon: "pin", run: () => library.pin(ids, !pinned) },
    { label: t("Copy their names"), icon: "label", run: () => copy(entries.map(({ key }) => key).join("\n"), t("The names are on the clipboard")) },
  ];
}
