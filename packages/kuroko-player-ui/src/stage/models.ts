// What the views know of characters that are models, which only the graphics card draws.

import { signal } from "nsh";

import type { CharacterSnapshot } from "../runtime/protocol";

/** Models that every stage on a graphics card opens. The others need a runtime that a game brings. */
const EVERYWHERE = /\.in[px]$/i;

const shapes = signal<ReadonlyMap<string, number>>(new Map());

/** Width over height of models that were opened, by the addresses of their files. */
export function learnShapes(known: Readonly<Record<string, number>> = {}): void {
  const news = Object.entries(known);
  if (news.length > 0) shapes.update((shapes) => new Map([...shapes, ...news]));
}

/** Width over height of the model at an address, once it was opened. */
export const shapeOf = (address: string): number | null => shapes().get(address) ?? null;

/** What the graphics card has to load for somebody. */
export function filesOf({ model, layers }: CharacterSnapshot): string[] {
  if (model === undefined) return layers;
  return EVERYWHERE.test(model.file) ? [model.file] : [model.file, ...layers];
}

/** Whether nobody needs to stand in for them while the graphics card gets ready. */
export const isDrawn = ({ model }: CharacterSnapshot): boolean => model !== undefined && EVERYWHERE.test(model.file);
