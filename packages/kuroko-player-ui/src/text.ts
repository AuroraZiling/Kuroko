// Text cut into what the typewriter reveals, and when.

import type { TextMark, TextRun } from "./runtime/protocol";

const REGION = "\\p{Regional_Indicator}";
/** A base character with everything that is drawn with it. */
const GRAPHEME = new RegExp(
  `${REGION}${REGION}|\\r\\n|[^\\p{M}\\u200d](?:\\p{M}|\\p{Emoji_Modifier}|\\u200d[^\\p{M}])*|[\\s\\S]`,
  "gu",
);

/** The characters of `text` as a reader counts them. */
export function graphemes(text: string): string[] {
  return text.match(GRAPHEME) ?? [];
}

/** What appears at once: a character, or a word with its annotation. */
export interface Unit {
  text: string;
  run: TextRun;
  /** How many Unicode scalar values come before it. */
  at: number;
}

/** Cuts runs into units. */
export function units(runs: readonly TextRun[]): Unit[] {
  const result: Unit[] = [];
  let at = 0;
  for (const run of runs) {
    for (const text of run.ruby === undefined ? graphemes(run.text) : [run.text]) {
      result.push({ text, run, at });
      at += [...text].length;
    }
  }
  return result;
}

/** The text without its styles, as screen readers and tests read it. */
export function plain(runs: readonly TextRun[]): string {
  return runs.map((run) => run.text).join("");
}

/** What the typewriter does, in order. */
export type Beat = { do: "show"; unit: number; ms: number } | { do: "pause"; ms: number | null } | { do: "cue" };

/** The steps of a line: marks come before the unit they stand at, and `ms` is how long a unit takes at speed 1. */
export function timeline(list: readonly Unit[], marks: readonly TextMark[]): Beat[] {
  const beats: Beat[] = [];
  let next = 0;
  const marksUpTo = (at: number) => {
    for (; next < marks.length && marks[next]!.at <= at; next++) {
      const mark = marks[next]!;
      beats.push(mark.kind === "cue" ? { do: "cue" } : { do: "pause", ms: mark.ms });
    }
  };
  list.forEach((unit, index) => {
    marksUpTo(unit.at);
    const length = unit.run.ruby === undefined ? 1 : graphemes(unit.text).length;
    beats.push({ do: "show", unit: index, ms: length / (unit.run.speed ?? 1) });
  });
  marksUpTo(Number.POSITIVE_INFINITY);
  return beats;
}
