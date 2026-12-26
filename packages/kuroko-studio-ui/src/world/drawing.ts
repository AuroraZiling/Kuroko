// What can be done with the expressions of somebody: by the list of them, and by the one that is shown large.

import { type Accessor, type Signal, signal } from "nsh";

import { type Naming, naming, pickAsset } from "../files";
import type { Item } from "../library/items";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import type { Commands } from "../ui";
import { t } from "../words";
import type { Looking } from "./looking";

/** What is asked for: a new one, words for the artist, or another name. */
export type Asked = { kind: "add" } | { kind: "describe" | "rename"; key: string };

export interface Drawing {
  studio: Studio;
  character: Accessor<CharacterCard>;
  looking: Looking;
  asked: Signal<Asked | null>;
  words: Signal<string>;
  /** What the words come to as a name. */
  named: Accessor<Naming>;
  item(key: string): Item;
  /** Files dropped on an expression are its picture, in what they wear. */
  take(key: string, files: string[]): void;
  /** Files dropped beside them are expressions named after them. */
  add(files: string[]): void;
  /** Asks for a file. */
  pick(key: string): Promise<void>;
  /** Asks for the name of a new one. */
  ask(): void;
  /** Takes the answer. */
  confirm(): void;
  commands(key: string): Commands;
}

export function drawing(studio: Studio, character: Accessor<CharacterCard>, looking: Looking): Drawing {
  const asked = signal<Asked | null>(null);
  const words = signal("");
  const { dress, see } = looking;
  const path = (key: string) => ["expressions", key];
  const item = (key: string): Item => ({ kind: "character", key: character().id, expression: key });
  const known = () => Object.keys(character().expressions);
  const named = (): Naming => {
    const question = asked();
    return naming(words(), known(), question?.kind === "rename" ? question.key : undefined);
  };
  const take = async (key: string, files: string[]) => {
    see(key);
    if (files[0]) await studio.replaceFace(character().id, key, files[0], dress());
  };
  const pick = async (key: string) => {
    const file = await pickAsset("sprite");
    if (file !== null) await take(key, [file]);
  };
  const open = (question: Asked, said: string) => {
    words.set(said);
    asked.set(question);
  };
  return {
    studio,
    character,
    looking,
    asked,
    words,
    named,
    item,
    take: (key, files) => void take(key, files),
    add: (files) =>
      void studio.bringFaces(character().id, files, dress()).then((placed) => {
        const last = placed.at(-1);
        if (last !== undefined) see(last.key);
      }),
    pick,
    ask: () => open({ kind: "add" }, ""),
    confirm: () => {
      const question = asked();
      if (question === null) return;
      if (question.kind === "describe") {
        asked.set(null);
        return studio.setCharacter(character().id, path(question.key), { placeholder: words().trim() });
      }
      // Somebody may have added one since the name was typed.
      const { key, trouble } = named();
      if (trouble !== null) return;
      asked.set(null);
      if (question.kind === "add" ? !studio.addExpression(character().id, key, `${character().name}, ${words().trim()}`) : key === question.key || !studio.rename(character().id, "expression", question.key, key)) return;
      see(key);
    },
    commands: (key) => [
      { label: t("Insert at this line"), icon: "plus", run: () => studio.hand.put(item(key)) },
      null,
      {
        label: character().sprites[key]?.layers.length ? t("Replace the picture of %{name}…", { name: key }) : t("Import a picture…"),
        icon: "image",
        run: () => void pick(key),
      },
      {
        label: t("Describe for the artist…"),
        icon: "paragraph",
        run: () => open({ kind: "describe", key }, character().sprites[key]?.description ?? ""),
      },
      ...(character().layers !== undefined && character().expressions[key] !== null
        ? [{ label: t("Draw it with the layers"), icon: "layers" as const, run: () => studio.stack(character().id, key) }]
        : []),
      { label: t("Rename…"), icon: "label", run: () => open({ kind: "rename", key }, key) },
      null,
      { label: t("Remove"), icon: "trash", danger: true, run: () => studio.setCharacter(character().id, path(key), null) },
    ],
  };
}
