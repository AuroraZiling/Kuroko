// Scenes as the visual editor's documents, directives as forms, and back. Every call takes the directives that the
// open game brings itself along, without which their lines could not be read.

import { type Accessor, type Signal, signal } from "nsh";
import { StudioScript } from "kuroko/studio";

import type { Card, DocNode, Json, OwnCall, OwnDirective, Placed } from "./types";

const known: Signal<readonly OwnDirective[]> = signal<readonly OwnDirective[]>([]);

/** The directives of the open game's own. */
export const ownDirectives: Accessor<readonly OwnDirective[]> = known;

/** Takes those of a game that was opened or changed. */
export function takeDirectives(directives: readonly OwnDirective[]): void {
  if (JSON.stringify(directives) !== JSON.stringify(known())) known.set(directives);
}

const callable: Signal<readonly OwnCall[]> = signal<readonly OwnCall[]>([]);

/** The screens and functions of the open game that scripts can call. */
export const ownCalls: Accessor<readonly OwnCall[]> = callable;

/** Takes those of a game that was opened or changed. */
export function takeCalls(calls: readonly OwnCall[]): void {
  if (JSON.stringify(calls) !== JSON.stringify(callable())) callable.set(calls);
}

const own = () => known() as unknown as Json;

/** A scene as a document. */
export const readScene = (source: string) => StudioScript.read(source, own()) as Placed;

/** The scene `source` with the document `doc` in it. What did not change stays as it is written. */
export const mergeScene = (source: string, doc: DocNode) =>
  StudioScript.merge(source, doc, own()) as Placed & { text: string };

/** The form of a directive. Throws what is wrong with it. */
export const cardOf = (source: string) => StudioScript.card(source, own()) as unknown as Card;

/** The directive with another value, or without one. Throws when it does not go there. */
export const setField = (source: string, key: string, value: string | null) => StudioScript.setField(source, key, value, own());

/** A plain value as an argument is written. */
export const literal = (value: Json): string => StudioScript.literal(value);

/** The directives that an option or a `{do: ...}` runs, one by one. */
export const actionsOf = (source: string): readonly string[] => (source === "" ? [] : StudioScript.actions(source, own()));
