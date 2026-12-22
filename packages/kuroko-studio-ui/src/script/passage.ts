// The passage at the caret, whichever editor it is in.

import { mergeScene, readScene } from "../native/script";
import type { DocNode, Json, Placed, Range } from "../native/types";
import type { Studio } from "../studio";
import { blockWrittenAt } from "./document";

export interface Passage {
  file: string;
  /** Which block of the scene it is. */
  index: number;
  block: DocNode;
  range: Range | null;
}

let read: { text: string; placed: Placed } | null = null;

function placedOf(text: string): Placed {
  if (read?.text !== text) read = { text, placed: readScene(text) };
  return read.placed;
}

/** What the caret is in. */
export function passage(studio: Studio): Passage | null {
  const caret = studio.caret();
  const text = caret && studio.buffer(caret.file)?.text();
  if (!caret || text === null || text === undefined) return null;
  const { doc, ranges } = placedOf(text);
  const index = blockWrittenAt(ranges, caret.at);
  const block = doc.content?.[index];
  return block ? { file: caret.file, index, block, range: ranges[index] ?? null } : null;
}

/** Writes a scene with other blocks in place of some of its own. */
function rewrite(studio: Studio, file: string, change: (blocks: DocNode[]) => DocNode[]): void {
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

/** Writes a directive below the passage at the caret, or at the end of the scene. */
export function writeBelow(studio: Studio, source: string): void {
  const file = studio.scene();
  if (file === null) return;
  const at = passage(studio);
  const node = { type: source.startsWith("@call") ? "call_block" : "directive_card", attrs: { source } };
  rewrite(studio, file, (blocks) => {
    const index = at?.file === file ? at.index + 1 : blocks.length;
    return [...blocks.slice(0, index), node, ...blocks.slice(index)];
  });
}
