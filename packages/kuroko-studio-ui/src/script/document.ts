// Positions in the visual editor's document, which count as ProseMirror's do, and the steps from one document to
// another.

import type { RichNodeJSON, RichStepJSON } from "nsh/base";

import type { DocNode, Position, Range } from "../native/types";

/** The nodes without content, which take one place. */
const LEAVES = new Set([
  "scene_header",
  "label_heading",
  "directive_card",
  "call_block",
  "speaker",
  "option_effect",
  "tag",
  "hard_break",
]);

/** The blocks that are one thing: a press selects them whole. */
export const CARDS = new Set(["scene_header", "label_heading", "directive_card", "call_block"]);

export function sizeOf(node: DocNode): number {
  if (node.type === "text") return node.text!.length;
  if (LEAVES.has(node.type)) return 1;
  return 2 + sizeOfAll(node.content ?? []);
}

export const sizeOfAll = (nodes: readonly DocNode[]): number => nodes.reduce((sum, node) => sum + sizeOf(node), 0);

/** Where the block `index` of a document starts. */
export function startOf(blocks: readonly DocNode[], index: number): number {
  return sizeOfAll(blocks.slice(0, index));
}

/** The block a position is in, or the one that starts there. */
export function blockAt(blocks: readonly DocNode[], position: number): number {
  let end = 0;
  for (const [index, block] of blocks.entries()) {
    end += sizeOf(block);
    if (position < end) return index;
  }
  return Math.max(0, blocks.length - 1);
}

/** Where the caret goes in a block that starts at `start`; `null` for one that is selected whole. */
export function textOf(block: DocNode, start: number): number | null {
  if (CARDS.has(block.type)) return null;
  // Past the starts of the block and what is around its text: the speaker, or the option.
  return start + (block.type === "dialogue_block" || block.type === "choice_block" ? 3 : 1);
}

/** The text of a paragraph or a line, with one character for everything in it that is not text. */
function wordsOf(node: DocNode): string {
  if (node.type === "text") return node.text!;
  if (LEAVES.has(node.type)) return "\uFFFC";
  const inside = node.type === "dialogue_block" ? node.content!.slice(1) : (node.content ?? []);
  return inside.map(wordsOf).join("");
}

/** Where a place in the text of `before` is in `after`: beside the words it was beside. */
export function carried(before: DocNode, after: DocNode, place: number): number {
  const [old, now] = [wordsOf(before), wordsOf(after)];
  let start = 0;
  while (start < old.length && start < now.length && old[start] === now[start]) start += 1;
  if (place <= start) return place;
  let end = 0;
  const most = Math.min(old.length, now.length) - start;
  while (end < most && old[old.length - 1 - end] === now[now.length - 1 - end]) end += 1;
  const left = old.length - place;
  return now.length - Math.max(0, Math.min(left, end));
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Whether only attributes tell two nodes apart, at any depth. */
function sameShape(a: DocNode, b: DocNode): boolean {
  if (a.type !== b.type || a.text !== b.text || !same(a.marks, b.marks)) return false;
  const [left, right] = [a.content ?? [], b.content ?? []];
  return left.length === right.length && left.every((node, index) => sameShape(node, right[index]!));
}

/** The steps that give `before`, which starts at `start`, the attributes of `after`. */
function attributes(before: DocNode, after: DocNode, start: number): RichStepJSON[] {
  const names = new Set([...Object.keys(before.attrs ?? {}), ...Object.keys(after.attrs ?? {})]);
  const steps: RichStepJSON[] = [...names]
    .filter((name) => !same(before.attrs?.[name], after.attrs?.[name]))
    .map((attr) => ({ stepType: "attr", pos: start, attr, value: after.attrs?.[attr] ?? null }));
  let at = start + 1;
  for (const [index, child] of (before.content ?? []).entries()) {
    steps.push(...attributes(child, after.content![index]!, at));
    at += sizeOf(child);
  }
  return steps;
}

const isEmptyLine = (block: DocNode | undefined) => block?.type === "narration_block" && (block.content ?? []).length === 0;

/**
 * The steps that turn the blocks of the page into `after`. What stays the same is left alone, and a block of which only
 * attributes change keeps its place, so that the caret and an open form stay where they are.
 */
export function difference(page: readonly DocNode[], after: readonly DocNode[]): RichStepJSON[] {
  // The page keeps an empty line below a last card, which no text has.
  const spare = isEmptyLine(page.at(-1)) && !isEmptyLine(after.at(-1));
  const before = spare ? page.slice(0, -1) : page;
  let first = 0;
  while (first < before.length && first < after.length && same(before[first], after[first])) first += 1;
  let last = 0;
  const most = Math.min(before.length, after.length) - first;
  while (last < most && same(before[before.length - 1 - last], after[after.length - 1 - last])) last += 1;
  const old = before.slice(first, before.length - last);
  const now = after.slice(first, after.length - last);
  if (old.length === 0 && now.length === 0) return [];
  const from = startOf(before, first);
  if (old.length === now.length && old.every((block, index) => sameShape(block, now[index]!))) {
    let at = from;
    return old.flatMap((block, index) => {
      const steps = attributes(block, now[index]!, at);
      at += sizeOf(block);
      return steps;
    });
  }
  return [replace(from, from + sizeOfAll(old), now)];
}

/** The line of the option `index` of a choice that is written from the line `start` on. */
export function lineOfOption(lines: readonly string[], start: number, index: number): number {
  let left = index;
  for (let at = start; at < lines.length; at += 1) {
    if (/^\s*- /.test(`${lines[at]} `) && left-- === 0) return at;
  }
  return start;
}

/** The option that is written at `line`, of a choice that is written from the line `start` on. */
export function optionAtLine(lines: readonly string[], start: number, line: number): number {
  const before = lines.slice(start, line + 1).filter((text) => /^\s*- /.test(`${text} `));
  return Math.max(0, before.length - 1);
}

/** Puts nodes in place of a range. */
export function replace(from: number, to: number, content: readonly DocNode[]): RichStepJSON {
  const slice = content.length > 0 ? { slice: { content: content as RichNodeJSON[] } } : {};
  return { stepType: "replace", from, to, ...slice };
}

/** The block that is written at a place, or the last one before it. */
export function blockWrittenAt(ranges: readonly (Range | null)[], at: Position): number {
  let found = 0;
  for (const [index, range] of ranges.entries()) {
    if (range === null) continue;
    const { line, column } = range.start;
    if (line > at.line || (line === at.line && column > at.column)) break;
    found = index;
  }
  return found;
}

/** Inline content without its first `size` places. */
export function without(content: readonly DocNode[], size: number): DocNode[] {
  const rest: DocNode[] = [];
  let left = size;
  for (const node of content) {
    const length = sizeOf(node);
    if (left >= length) {
      left -= length;
      continue;
    }
    rest.push(left > 0 ? { ...node, text: node.text!.slice(left) } : node);
    left = 0;
  }
  return rest;
}
