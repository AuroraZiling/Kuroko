// How the characters look.

import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";

/** The face they have where the script says nothing else. */
export function usualFace(card: CharacterCard): string {
  return "normal" in card.expressions ? "normal" : (Object.keys(card.expressions)[0] ?? "normal");
}

/** Where to load a face from, from the lowest layer to the highest. None while it is still to be drawn. */
export function layersOf(studio: Studio, card: CharacterCard | undefined, expression: string): string[] {
  const sprite = card?.sprites[expression];
  return sprite === undefined || sprite.missing.length > 0 ? [] : sprite.layers.map((file) => studio.url(file));
}

/** How many of their faces are still to be drawn. */
export function toDraw(card: CharacterCard): number {
  return Object.values(card.sprites).filter(({ layers, missing }) => layers.length === 0 || missing.length > 0).length;
}
