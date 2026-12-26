// What putting something in at the line on the stage would do, said before it is done.

import type { Aim } from "../library/hand";
import { type Item, sourceOf, spaced } from "../library/items";
import { directiveName, fieldTitle, readCard } from "../script/directives";
import { glance } from "../script/glance";
import { isBelow, passage } from "../script/passage";
import type { Studio } from "../studio";
import { listed } from "../wording";
import { t } from "../words";

/** How many letters of a line are enough to know it by. */
const KNOWN = 44;

/** Words of the script as they are read, without what is written into them. */
export function plain(words: string): string {
  const read = words.replaceAll(/\{[^{}]*\}/g, "").replaceAll(/[*_]{1,2}/g, "").replaceAll(/\s+/g, " ").trim();
  return read.length > KNOWN ? `${read.slice(0, KNOWN).trimEnd()}…` : read;
}

/** Without a line on the stage it goes below the caret. */
export function below(studio: Studio, item: Item): Aim {
  if (isBelow(studio, sourceOf(studio, item))) return { does: "nothing", says: t("It is at this line already") };
  return { does: "insert", says: passage(studio) === null ? t("At the end of the scene") : t("Below the line at the caret") };
}

/** The first line that is another one, in both texts. */
function firstChange(before: string, after: string): { was: string; is: string } | null {
  const [old, now] = [before.split("\n"), after.split("\n")];
  const at = now.findIndex((line, index) => line !== old[index]);
  if (at < 0) return null;
  // With as many lines as before one of them was changed. Else there is a new one.
  return { was: old.length === now.length ? (old[at] ?? "") : "", is: now[at]! };
}

/** In whose place something comes, and what is given up with it: what was said about the other one alone. */
export function instead(studio: Studio, was: string, is: string): string {
  const says = t("Instead of “%{words}”", { words: glance(studio, was).words });
  const [old, now] = [readCard(was), readCard(is)];
  if (typeof old === "string" || typeof now === "string") return says;
  const gone = old.fields.filter(({ key, value }) => value !== null && (now.fields.find((field) => field.key === key)?.value ?? null) === null);
  return gone.length === 0 ? says : t("%{says}. Reset: %{fields}", { says, fields: listed(gone.map((field) => (field.key === "description" ? t("Description") : fieldTitle(field)))) });
}

/** What a change of the script does to it: `before` and `after` are the whole file, `words` what is said there. */
export function aimOf(studio: Studio, item: Item, before: string, after: string, words: string | null): Aim {
  const change = firstChange(before, after);
  if (change === null) return { does: "nothing", says: t("It is at this line already") };
  const { was, is } = change;
  if (was === "") return { does: "insert", says: words ? t("Before “%{words}”", { words: plain(words) }) : t("At this line") };
  if (!was.startsWith("@")) {
    if (item.kind === "voice") return { does: is.includes("voice") && was.includes("voice") ? "replace" : "insert", says: t("The voice of this line") };
    // The face stands in brackets after who says it.
    const face = /^\*\*[^*]+\*\*\s*\(([^)]*)\)/.exec(was)?.[1]?.split(",")[0];
    return face ? { does: "replace", says: t("Instead of “%{words}”", { words: spaced(face) }) } : { does: "insert", says: t("Says it: %{expression}", { expression: "expression" in item ? spaced(item.expression ?? "") : "" }) };
  }
  const it = glance(studio, was).words;
  if (item.kind !== "mask") return { does: "replace", says: instead(studio, was, is) };
  const read = readCard(was);
  const follows = typeof read !== "string" && ["bg", "cg"].includes(directiveName(was)) && read.fields.some(({ key, value }) => key === "transition" && value);
  return { does: follows ? "replace" : "insert", says: t("“%{key}” comes with it", { key: it }) };
}
