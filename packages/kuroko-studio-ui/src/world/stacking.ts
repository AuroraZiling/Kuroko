// The layers of a character's card, to be changed.

import type { Layer } from "kuroko-player-ui";

import type { Dress } from "../library/faces";
import { spaced } from "../library/items";
import type { CardLayer, CharacterCard, Naming } from "../native/types";
import { listed } from "../wording";
import { t } from "../words";

export const NAMINGS = ["expression", "outfit", "pose"] as const satisfies readonly Naming[];

/** A layer with everything a card may say about it. */
export interface Opened {
  image: string;
  offset: [number, number] | null;
  when: { readonly [what in Naming]: readonly string[] };
}

const each = (names: string | readonly string[] = []) => (typeof names === "string" ? [names] : names);

export function opened(layer: CardLayer): Opened {
  const { image, offset = null, when = {} } = typeof layer === "string" ? { image: layer } : layer;
  return { image, offset, when: { expression: each(when.expression), outfit: each(when.outfit), pose: each(when.pose) } };
}

/** As short as the card can have it. */
export function closed({ image, offset, when }: Opened): CardLayer {
  const only = NAMINGS.filter((what) => when[what].length > 0).map((what) => [what, when[what].length === 1 ? when[what][0]! : [...when[what]]]);
  if (offset === null && only.length === 0) return image;
  return { image, ...(offset && { offset }), ...(only.length > 0 && { when: Object.fromEntries(only) }) };
}

/** How somebody looks. */
export interface Look extends Dress {
  expression: string;
}

const lookFor = (look: Look, what: Naming) => (what === "expression" ? look.expression : look[what]) ?? null;

/** Whether a layer is there when they look like this. */
export const shows = ({ when }: Opened, look: Look): boolean =>
  NAMINGS.every((what) => when[what].length === 0 || when[what].includes(lookFor(look, what) ?? ""));

/** Whether a layer has a picture of its own for each expression, outfit or pose. */
export const varies = ({ image }: Pick<Opened, "image">, what: Naming): boolean => image.includes(`{${what}}`);

/** The picture of a layer when they look like this. */
export const fileOf = ({ image }: Opened, look: Look): string =>
  NAMINGS.reduce((path, what) => path.replaceAll(`{${what}}`, lookFor(look, what) ?? ""), image);

/** What a layer is called: after its file, or the folder with its files. */
export function titleOf({ image }: Pick<Opened, "image">): string {
  const parts = image.replace(/\.[^./]*$/, "").split("/");
  const named = parts.slice(3).findLast((part) => !part.includes("{")) ?? parts.findLast((part) => !part.includes("{"));
  return spaced(named ?? image);
}

/** What the names of a card are for, in words. */
export function wordFor(what: Naming): string {
  return what === "expression" ? t("expression") : what === "outfit" ? t("outfit") : t("pose");
}

/** The names a card has of a kind. */
export const namesOf = (card: CharacterCard, what: Naming): readonly string[] =>
  what === "expression" ? Object.keys(card.expressions) : ((what === "outfit" ? card.outfits : card.poses) ?? []);

/** When a layer is there and what it has pictures for, in a line; `null` for one that is always the same. */
export function wordsAbout(layer: Opened): string | null {
  const own = NAMINGS.filter((what) => varies(layer, what)).map((what) => t("one for each %{what}", { what: wordFor(what) }));
  const only = NAMINGS.filter((what) => layer.when[what].length > 0).map((what) => t("only with %{names}", { names: listed(layer.when[what].map(spaced)) }));
  const words = [...own, ...only];
  return words.length > 0 ? words.join(" · ") : null;
}

/** The layers in another order; `null` where the lowest would not be as large as everything. */
export function reordered(layers: readonly Opened[], from: number, to: number): Opened[] | null {
  const next = [...layers];
  const [moved] = next.splice(from, 1);
  if (moved === undefined || to < 0 || to > next.length) return null;
  next.splice(to, 0, moved);
  return next[0]!.offset === null ? next : null;
}

/** A layer as a picture; `null` where its file is still to come. */
export const pictureOf = (layer: Opened, look: Look, missing: readonly string[], url: (file: string) => string): Layer | null => {
  const file = fileOf(layer, look);
  return missing.includes(file) ? null : { url: url(file), offset: layer.offset };
};
