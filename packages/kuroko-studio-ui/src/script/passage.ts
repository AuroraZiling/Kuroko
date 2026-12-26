// The passage at the caret, whichever editor it is in.

import { actionsOf, mergeScene, ownDirectives, readScene } from "../native/script";
import type { DocNode, Json, OwnDirective, Placed, Range } from "../native/types";
import type { Caret, Studio } from "../studio";
import { directiveName, LEADS, readCard } from "./directives";
import { blockWrittenAt, optionAtLine } from "./document";

export interface Passage {
  file: string;
  /** Which block of the scene it is. */
  index: number;
  block: DocNode;
  range: Range | null;
  /** Of a choice: which of its options. */
  option: number;
}

let read: { text: string; own: readonly OwnDirective[]; placed: Placed } | null = null;

export function placedOf(text: string): Placed {
  const own = ownDirectives();
  if (read?.text !== text || read.own !== own) read = { text, own, placed: readScene(text) };
  return read.placed;
}

/** What the caret is in, or this place. */
export function passage(studio: Studio, caret: Caret | null = studio.caret()): Passage | null {
  const text = caret && studio.buffer(caret.file)?.text();
  if (!caret || text === null || text === undefined) return null;
  const { doc, ranges } = placedOf(text);
  const index = blockWrittenAt(ranges, caret.at);
  const block = doc.content?.[index];
  if (!block) return null;
  const range = ranges[index] ?? null;
  const choice = block.type === "choice_block" && range !== null;
  const option = choice ? optionAtLine(text.split("\n"), range.start.line, caret.at.line) : 0;
  return { file: caret.file, index, block, range, option };
}

/** The last of these directives at the caret or above it, in the same part of the scene, and the picture or sound it is about. */
export function lastAbove(studio: Studio, names: readonly string[]): (Passage & { key: string }) | null {
  const at = passage(studio);
  const text = at && studio.buffer(at.file)?.text();
  if (!at || text === undefined || text === null) return null;
  const { doc, ranges } = placedOf(text);
  for (let index = at.index; index >= 0; index -= 1) {
    const block = doc.content?.[index];
    if (block === undefined || block.type === "label_heading") return null;
    const source = String(block.attrs?.["source"] ?? "");
    if (block.type !== "directive_card" || !names.includes(directiveName(source))) continue;
    const card = readCard(source);
    const key = typeof card === "string" ? undefined : card.fields.find(({ key }) => key === "key")?.value;
    return key ? { file: at.file, index, block, range: ranges[index] ?? null, option: 0, key } : null;
  }
  return null;
}

/** Writes a scene with other blocks in place of some of its own. */
export function rewrite(studio: Studio, file: string, change: (blocks: DocNode[]) => DocNode[]): void {
  studio.settle();
  const text = studio.buffer(file)?.text();
  if (text === undefined) return;
  const { doc } = placedOf(text);
  const content = change([...(doc.content ?? [])]);
  studio.write(file, mergeScene(text, { ...doc, content }).text, "tool");
}

/** Changes the attributes of a passage, or of the node of type `inside` in it. */
export function change(studio: Studio, at: Passage, attrs: { [name: string]: Json }, inside?: string): void {
  rewrite(studio, at.file, (blocks) => {
    const block = blocks[at.index];
    if (block?.type !== at.block.type) return blocks;
    const set = (node: DocNode): DocNode => ({ ...node, attrs: { ...node.attrs, ...attrs } });
    blocks[at.index] =
      inside === undefined
        ? set(block)
        : { ...block, content: (block.content ?? []).map((node) => (node.type === inside ? set(node) : node)) };
    return blocks;
  });
}

/** Changes what the option at the caret does. */
export function changeOption(studio: Studio, at: Passage, attrs: { [name: string]: Json }): void {
  options(studio, at, (list) => list.map((option, index) => (index === at.option ? withEffect(option, () => attrs) : option)));
}

type Attrs = { [name: string]: Json };

function withEffect(option: DocNode, change: (attrs: Attrs) => Attrs): DocNode {
  const content = (option.content ?? []).map((node) =>
    node.type === "option_effect" ? { ...node, attrs: { ...node.attrs, ...change(node.attrs ?? {}) } } : node,
  );
  return { ...option, content };
}

/** Gives the choice at the caret so many seconds, or all the time there is. */
export function limitChoice(studio: Studio, at: Passage, seconds: number | null): void {
  change(studio, at, { timeout: seconds === null ? null : `${seconds}s` });
}

/** Has the option at the caret taken once the time is over. */
export function fallBackTo(studio: Studio, at: Passage): void {
  options(studio, at, (list) => list.map((option, index) => ({ ...option, attrs: { ...option.attrs, fallback: index === at.option } })));
}

/** Takes the option at the caret away, and the choice with its last one. */
export function removeOption(studio: Studio, at: Passage): void {
  options(studio, at, (list) => list.filter((_, index) => index !== at.option));
}

function options(studio: Studio, at: Passage, change: (list: DocNode[], blocks: DocNode[]) => DocNode[]): void {
  rewrite(studio, at.file, (blocks) => {
    const block = blocks[at.index];
    if (block?.type !== "choice_block") return blocks;
    const content = change(block.content ?? [], blocks);
    blocks.splice(at.index, 1, ...(content.length > 0 ? [{ ...block, content }] : []));
    return blocks;
  });
}

/** Adds an `@elif` or an `@else` to the condition whose first line is at the caret. */
export function addBranch(studio: Studio, at: Passage, source: string): void {
  rewrite(studio, at.file, (blocks) => {
    const ends = branchesOf(blocks, at.index);
    const otherwise = ends.find((index) => blocks[index]!.attrs?.["source"] === "@else");
    const before = otherwise ?? ends.at(-1) ?? blocks.length;
    // A line to write in is no part of the script until there is something in it.
    blocks.splice(before, 0, { type: "directive_card", attrs: { source } });
    return blocks;
  });
}

/** Takes the condition away whose first line is at the caret. The lines in it stay. */
export function removeCondition(studio: Studio, at: Passage): void {
  rewrite(studio, at.file, (blocks) => {
    const gone = new Set([at.index, ...branchesOf(blocks, at.index)]);
    return blocks.filter((_, index) => !gone.has(index));
  });
}

/** Whether the condition whose first line is at the caret has an `@else`. */
export function hasOtherwise(studio: Studio, at: Passage): boolean {
  const text = studio.buffer(at.file)?.text();
  if (text === undefined) return false;
  const blocks = placedOf(text).doc.content ?? [];
  return branchesOf(blocks, at.index).some((index) => blocks[index]!.attrs?.["source"] === "@else");
}

/** The other lines of the condition that starts at `first`, up to its `@endif`. */
export function branchesOf(blocks: readonly DocNode[], first: number): number[] {
  const found: number[] = [];
  let deep = 0;
  for (let index = first + 1; index < blocks.length; index += 1) {
    const name = /^@(if|elif|else|endif)\b/.exec(String(blocks[index]!.attrs?.["source"] ?? ""))?.[1];
    if (name === "if") deep += 1;
    else if (name === "endif" && deep > 0) deep -= 1;
    else if (name !== undefined && deep === 0) {
      found.push(index);
      if (name === "endif") break;
    }
  }
  return found;
}

/** Adds a part to the end of the scene, called what the option at the caret says, which leads there now. */
export function leadToNewPart(studio: Studio, at: Passage, title: string): void {
  options(studio, at, (list, blocks) => {
    const label = labelFor(title, blocks);
    blocks.push({ type: "label_heading", attrs: { label, title: title.trim() } });
    return list.map((option, index) =>
      index === at.option ? withEffect(option, (attrs) => ({ actions: leading(String(attrs["actions"] ?? ""), label) })) : option,
    );
  });
}

/** What an option does, with a jump to `label` at its end. */
function leading(actions: string, label: string): string {
  const others = actionsOf(actions).filter((action) => !LEADS.includes(directiveName(action)));
  return [...others, `@jump #${label}`].join("; ");
}

export function labelFor(title: string, blocks: readonly DocNode[]): string {
  const taken = new Set(blocks.map(({ attrs }) => attrs?.["label"]));
  const words = title.toLowerCase().match(/[a-z0-9]+/g) ?? [];
  let name = "";
  for (const word of words) if (name.length + word.length < 24) name += `${name === "" ? "" : "_"}${word}`;
  if (!/^[a-z]/.test(name)) name = `part${name === "" ? "" : `_${name}`}`;
  let label = name;
  for (let count = 2; taken.has(label); count += 1) label = `${name}_${count}`;
  return label;
}

/** What is only staged, and nothing that is told. */
const STAGED = new Set(["scene_header", "directive_card", "comment_block"]);

/**
 * Where what goes in at `index` belongs: not above the first label, where it would begin a part of its own before the
 * story does.
 */
export function inStory(blocks: readonly DocNode[], index: number): number {
  const first = blocks.findIndex(({ type }) => type === "label_heading");
  return index <= first && blocks.slice(0, first).every(({ type }) => STAGED.has(type)) ? first + 1 : index;
}

/** Whether `source` is what comes below the passage at the caret already, so that `writeBelow` writes nothing. */
export function isBelow(studio: Studio, source: string): boolean {
  const at = passage(studio);
  const text = at && studio.buffer(at.file)?.text();
  if (!at || text === undefined || text === null) return false;
  const blocks = placedOf(text).doc.content ?? [];
  return blocks[inStory(blocks, at.index + 1)]?.attrs?.["source"] === source;
}

/** Writes a directive below the passage at the caret, or at the end of the scene. Once is enough. */
export function writeBelow(studio: Studio, source: string): void {
  const file = studio.scene();
  if (file === null) return;
  const at = passage(studio);
  const node = { type: source.startsWith("@call") ? "call_block" : "directive_card", attrs: { source } };
  rewrite(studio, file, (blocks) => {
    const index = at?.file === file ? inStory(blocks, at.index + 1) : blocks.length;
    if (blocks[index]?.attrs?.["source"] === source) return blocks;
    return [...blocks.slice(0, index), node, ...blocks.slice(index)];
  });
}
