// How the characters look.

import { type Layer, layered } from "kuroko-player-ui";

import type { CharacterCard, Sprite } from "../native/types";
import type { Studio } from "../studio";

/** The face they have where the script says nothing else. */
export function usualFace(card: CharacterCard): string {
  return "normal" in card.expressions ? "normal" : (Object.keys(card.expressions)[0] ?? "normal");
}

/** What somebody wears and how they stand; the first the card has where it says nothing. */
export interface Dress {
  outfit?: string | null;
  pose?: string | null;
}

/** The files of a face in a dress. */
export function spriteOf(studio: Studio, card: CharacterCard | undefined, expression: string, dress: Dress = {}): Sprite | undefined {
  const [outfit, pose] = [dress.outfit ?? null, dress.pose ?? null];
  if (card === undefined || (outfit === null && pose === null)) return card?.sprites[expression];
  return (studio.project.sprite(card.id, expression, outfit, pose) as unknown as Sprite | null) ?? undefined;
}

/** Where to load a face from, from the lowest layer to the highest. None while it is still to be drawn. */
export function layersOf(studio: Studio, card: CharacterCard | undefined, expression: string, dress?: Dress): Layer[] {
  const sprite = spriteOf(studio, card, expression, dress);
  return sprite === undefined || sprite.missing.length > 0 ? [] : layered(sprite.layers, sprite.offsets, (file) => studio.url(file));
}

/** Whether every player shows them as a model, so that nobody sees a picture. */
export const isPlayed = (card: CharacterCard): boolean => /\.in[px]$/i.test(card.model?.file ?? "");

/** How many of their faces are still to be drawn. */
export function toDraw(card: CharacterCard): number {
  if (isPlayed(card)) return 0;
  return Object.values(card.sprites).filter(({ layers, missing }) => layers.length === 0 || missing.length > 0).length;
}
