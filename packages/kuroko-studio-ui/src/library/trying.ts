// What a line of the script shows or plays, as something of the library: to be looked at, listened to, and exchanged for
// another one of its kind.

import type { AssetKind } from "../native/types";
import { directiveName, readCard } from "../script/directives";
import { instead } from "../stage/aim";
import type { Studio } from "../studio";
import { say } from "../ui";
import { t } from "../words";
import { facesOf } from "./commands";
import { usualFace } from "./faces";
import { HEARD } from "./hearing";
import { inPlaceOf, type Item, lookOf, spaced } from "./items";
import type { Goal } from "./looking";

/** The directives whose `key` is a file. */
const KEYED: readonly string[] = ["bg", "cg", "prop", "video", ...HEARD];

/** What a directive shows or plays; `null` where there is nothing to look at or to listen to. */
export function itemIn(studio: Studio, source: string): Item | null {
  const name = directiveName(source);
  if (name !== "show" && !KEYED.includes(name)) return null;
  const card = readCard(source);
  if (typeof card === "string") return null;
  const value = (key: string) => card.fields.find((field) => field.key === key)?.value ?? null;
  if (name !== "show") {
    const key = value("key");
    return key === null || key === "" ? null : ({ kind: name, key } as Item);
  }
  const who = studio.snapshot().characters.find(({ id, name: called, aliases }) => [id, called, ...aliases].includes(value("character") ?? ""));
  return who === undefined ? null : { kind: "character", key: who.id, expression: value("expression") ?? usualFace(who) };
}

/** Everything that could be there as well, itself included. */
export function othersOf(studio: Studio, item: Item): Item[] {
  if (item.kind === "character") {
    const card = studio.character(item.key);
    return card === undefined ? [item] : facesOf(card);
  }
  const { assets, unresolved } = studio.snapshot();
  const all = [...assets, ...unresolved].filter(({ kind }) => kind === item.kind).map(({ key }) => ({ kind: item.kind, key }) as Item);
  return all.some(({ key }) => key === item.key) ? all : [item, ...all];
}

/** Another one in place of what a directive has; `write` gives it its new words, unless `there` tells that it is another one by now. */
export function inDirective(studio: Studio, source: string, there: () => string | null, write: (source: string) => void): Goal {
  return {
    aim: (item) => {
      const next = inPlaceOf(source, item);
      return next === null || next === source ? { does: "nothing", says: t("It is at this line already") } : { does: "replace", says: instead(studio, source, next) };
    },
    put: (item) => {
      const next = inPlaceOf(source, item);
      if (there() !== source) return say({ kind: "problem", title: t("Nothing was changed"), detail: t("The line is another one by now.") });
      if (next !== null && next !== source) write(next);
    },
  };
}

/** Another face of the one who is in a form. */
export function inFace(now: string | null, there: () => string | null, write: (expression: string) => void): Goal {
  const face = (item: Item) => (item.kind === "character" ? (item.expression ?? null) : null);
  return {
    aim: (item) =>
      face(item) === null || face(item) === now
        ? { does: "nothing", says: t("It is at this line already") }
        : now === null
          ? { does: "insert", says: t("Here is none yet") }
          : { does: "replace", says: t("Instead of “%{words}”", { words: spaced(now) }) },
    put: (item) => {
      if (there() !== now) return say({ kind: "problem", title: t("Nothing was changed"), detail: t("The line is another one by now.") });
      if (face(item) !== null && face(item) !== now) write(face(item)!);
    },
  };
}

/** Another one in place of the value of a field. */
export function inField(studio: Studio, kind: AssetKind, now: string | null, there: () => string | null, write: (key: string) => void): Goal {
  return {
    aim: (item) =>
      item.key === now
        ? { does: "nothing", says: t("It is at this line already") }
        : now === null || now === ""
          ? { does: "insert", says: t("Here is none yet") }
          : { does: "replace", says: t("Instead of “%{words}”", { words: lookOf(studio, { kind, key: now } as Item).name }) },
    put: (item) => {
      if (there() !== now) return say({ kind: "problem", title: t("Nothing was changed"), detail: t("The line is another one by now.") });
      if (item.key !== now) write(item.key);
    },
  };
}
