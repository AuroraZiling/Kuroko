// Where the writer is, in a way that can be found again: by what is written there and what it is a part of, and not only by
// a number that is another line by then.

import type { Position } from "./native/types";
import type { DrawerPart, LookPart, ScriptMode, Section, Tongue, View } from "./studio";

/** Where the caret is in its line or its block, for the editor that says so. */
export interface Mark {
  mode: ScriptMode;
  /** The caret and the other end of what is selected: characters of the line, or places in the block. */
  head: number;
  anchor: number;
  /** How many lines the other end is from it. */
  lines: number;
  /** How far down the page it is, in points. */
  top: number | null;
}

/** A place in a text. */
export interface Spot {
  file: string;
  line: number;
  column: number;
  /** The part of the scene it is in, and how many lines below its name. */
  label: string | null;
  below: number;
  /** What tells the line from others. The words themselves are in the game, and nowhere else. */
  print: string;
  mark: Mark | null;
}

export interface Place {
  view: View;
  section: Section;
  lookPart: LookPart;
  tongue: Tongue;
  drawer: DrawerPart;
  mode: ScriptMode;
  scene: string | null;
  person: string | null;
  collection: string | null;
  record: string | null;
  page: string | null;
  /** The caret in the scene, and in the page. */
  spot: Spot | null;
  leaf: Spot | null;
}

/** A name for a part of a scene, and the line it is written in. */
interface Part {
  id: string;
  line: number;
}

/** A short print of a line. */
function printOf(line: string): string {
  let print = 0x811c9dc5;
  for (const letter of line.trim()) print = Math.imul(print ^ letter.codePointAt(0)!, 0x01000193);
  return (print >>> 0).toString(36);
}

/** The place at a line of `text`. */
export function spotAt(file: string, text: string, { line, column }: Position, parts: readonly Part[], mark: Mark | null): Spot {
  const part = parts.findLast((part) => part.line <= line);
  return { file, line, column, label: part?.id ?? null, below: line - (part?.line ?? 0), print: printOf(text.split("\n")[line] ?? ""), mark };
}

/**
 * Where a place is in `text` as that is by now: at the same words, the nearest of them where there are several; else as far
 * below the name of its part, unless that is another part; else at the name, or the start. Only at the same words the caret
 * can be exactly where it was.
 */
export function found(spot: Spot, text: string, parts: readonly Part[]): { at: Position; mark: Mark | null } {
  const lines = text.split("\n");
  const same = lines.flatMap((line, at) => (printOf(line) === spot.print ? [at] : []));
  const nearest = same.sort((one, other) => Math.abs(one - spot.line) - Math.abs(other - spot.line))[0];
  if (nearest !== undefined) return { at: { line: nearest, column: spot.column }, mark: spot.mark };
  const part = parts.findIndex(({ id }) => id === spot.label);
  const [start, end] = [parts[part]?.line ?? parts[0]?.line ?? 0, parts[part + 1]?.line ?? lines.length];
  const line = part !== -1 && start + spot.below < end ? start + spot.below : start;
  return { at: { line, column: /^\s*/.exec(lines[line] ?? "")![0].length }, mark: null };
}

/** How many places can be gone back to. */
const KEPT = 50;

/** The places the writer came from, and those they went back from. */
export interface Trail {
  readonly back: readonly Place[];
  readonly ahead: readonly Place[];
}

export const NOWHERE: Trail = { back: [], ahead: [] };

/** With one more to go back to. Where they had gone back from is another way now. */
export const left = ({ back }: Trail, from: Place): Trail => ({ back: [...back, from].slice(-KEPT), ahead: [] });

/** The nearest place in a direction that is still `there`, and what is left of the others. */
export function turned({ back, ahead }: Trail, forth: boolean, from: Place, there: (place: Place) => boolean): { to: Place; trail: Trail } | null {
  const ways = forth ? ahead : back;
  const at = ways.findLastIndex(there);
  if (at === -1) return null;
  const [rest, others] = [ways.slice(0, at), [...(forth ? back : ahead), from]];
  return { to: ways[at]!, trail: forth ? { back: others, ahead: rest } : { back: rest, ahead: others } };
}
