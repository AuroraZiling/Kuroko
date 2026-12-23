import { Clipboard, type JSX, type Signal, signal } from "nsh";
import {
  command,
  createRichEditor,
  defineExtension,
  deleteRange,
  History,
  richExtension,
  RichEditorPlugin,
  type RichEditorSession,
  type RichNodeViewProps,
  type RichStepJSON,
  setNodeSelection,
  setTextSelection,
  suggestion,
  TrailingNode,
} from "nsh/base";
import { StudioScript } from "kuroko/studio";

import type { Buffer } from "../buffer";
import { mergeScene, readScene } from "../native/script";
import type { CharacterCard, DocNode, Position, Range } from "../native/types";
import type { Studio } from "../studio";
import { blockAt, blockWrittenAt, CARDS, carried, difference, replace, sizeOf, startOf, textOf, without } from "./document";

/** How long the writer rests before the text is written. */
const REST_MS = 80;

type Spec = Record<string, unknown>;
const SCHEMA = StudioScript.schema() as unknown as { nodes: [string, Spec][]; marks: [string, Spec][] };

/** How far blocks inside conditions stand in. */
const DEPTHS = ["", "pl-5", "pl-10", "pl-15", "pl-20"];

/** What draws the nodes that are not text. */
export type Views = { [node: string]: (visual: Visual) => (props: RichNodeViewProps) => JSX.Element };

interface Resolved {
  depth: number;
  start: number;
  end: number;
  parent: string;
}

/** The menus that typing opens. */
export const TRIGGERS = [
  { key: "slash", char: "/", startOfLine: true },
  { key: "at", char: "@", startOfLine: true },
  { key: "tag", char: "{", anyPrefix: true },
] as const;
export type Trigger = (typeof TRIGGERS)[number]["key"];

const none: DocNode = { type: "narration_block" };

/** A document's blocks. There is always a line to write in. */
function blocksOf(doc: DocNode): DocNode[] {
  const blocks = doc.content ?? [];
  return blocks.every((block) => block.type === "scene_header") ? [...blocks, none] : blocks;
}

/**
 * One scene in the visual editor. The scene's text is the truth: what is done here is merged into it, which leaves
 * everything else as it is written, and what others do to it is taken in as steps of this editor's own history.
 */
export class Visual {
  readonly editor: RichEditorSession;
  readonly studio: Studio;
  readonly buffer: Buffer;
  /** Counts the changes of the document and the selection. */
  readonly revision: Signal<number>;
  /** Where each block is written. */
  #ranges: (Range | null)[] = [];
  /** The editor's revision that the text has. */
  #written = -1;
  /** The text has changes that are not here yet. */
  #behind = false;
  #rest: number | undefined;
  readonly #forms = new Set<{ at: () => number | null; open: () => void }>();
  readonly #keys = new RichEditorPlugin("depth");
  /** The keys of whole blocks, while some are selected. */
  readonly #blockKeys = new RichEditorPlugin("blocks");
  /** The start of the line at the caret, as it was after the last change. */
  #typed = { start: -1, text: "" };
  /** Scrolls to a position. */
  reveal: (position: number) => void = () => {};
  /** Whether this editor is the one in view. */
  shown: () => boolean = () => false;

  readonly #writer = () => this.write();
  readonly #unwatch: () => void;

  constructor(studio: Studio, buffer: Buffer, views: Views) {
    this.studio = studio;
    this.buffer = buffer;
    const window = new Map(
      Object.entries(studio.shortcuts)
        .filter(([keystroke]) => keystroke.startsWith("mod+"))
        // As ProseMirror writes them: `Mod-Shift-m`.
        .map(([keystroke, run]) => [keystroke.replace("mod+", "Mod-").replace("shift+", "Shift-"), run]),
    );
    this.#keys
      .captureKeys(["Mod-Enter", ...window.keys()], (key) => (window.get(key) ?? (() => this.openCurrent()))())
      .handlePaste((_slice, { text }) => this.#paste(text));
    this.#keys.capturing = true;
    this.#blockKeys.captureKeys(["Mod-c", "Mod-x"], (key) => this.#copy(key === "Mod-x"));
    const node = ([name, spec]: [string, Spec]) => {
      const view = views[name];
      return defineExtension({
        name,
        node: spec,
        topNode: name === "doc",
        ...(view ? { addNodeView: () => view(this) } : {}),
      });
    };
    this.editor = createRichEditor({
      extensions: [
        ...SCHEMA.nodes.map(node),
        ...SCHEMA.marks.map(([name, mark]) => defineExtension({ name, mark })),
        History,
        TrailingNode.configure({ node: "narration_block" }),
        richExtension("scene_keys"),
        // Before the keys of the text, so that Enter takes what a menu offers.
        defineExtension({
          name: "menus",
          priority: 1000,
          addProseMirrorPlugins: () => [
            this.#keys,
            this.#blockKeys,
            ...TRIGGERS.map((trigger) => suggestion({ ...trigger, captureKeys: ["ArrowUp", "ArrowDown", "Enter", "Tab"] })),
          ],
        }),
      ],
      doc: { type: "doc", content: blocksOf(readScene(buffer.text()).doc) },
    });
    this.revision = signal(this.editor.revision);
    this.#settle();
    // The caret waits in the first line and not on the title.
    const blocks = this.blocks();
    const first = blocks.findIndex(({ type }) => type === "narration_block" || type === "dialogue_block");
    if (first >= 0) this.#caret(blocks[first]!, startOf(blocks, first));
    this.editor.on("revision", ({ revision }) => {
      this.#blockKeys.capturing = this.#span() !== null;
      this.revision.set(revision);
      this.look();
    });
    this.editor.on("update", () => {
      this.#shape();
      clearTimeout(this.#rest);
      this.#rest = setTimeout(() => this.write(), REST_MS);
    });
    this.editor.on("blur", () => studio.save(buffer.file));
    buffer.writers.add(this.#writer);
    this.#unwatch = buffer.watch(() => {
      if (buffer.origin === "visual") return;
      this.#behind = true;
      if (this.shown()) this.catchUp();
    });
  }

  blocks(): DocNode[] {
    return (this.editor.getJSON() as DocNode).content ?? [];
  }

  /** Writes what is left to write, and stops. */
  leave(): void {
    this.write();
    this.buffer.writers.delete(this.#writer);
    this.#unwatch();
  }

  // Between the document and the text

  /** Writes what was done here into the text. */
  write(): void {
    clearTimeout(this.#rest);
    if (this.#behind || this.editor.revision === this.#written) return;
    this.studio.write(this.buffer.file, this.#settle(), "visual");
    this.look();
  }

  /** Says where the caret is: the rehearsal follows it. */
  look(): void {
    const at = this.shown() ? this.place() : null;
    if (at !== null) this.studio.look(this.buffer.file, at);
  }

  /** Takes in what others did to the text. */
  catchUp(): void {
    if (!this.#behind) return;
    this.#behind = false;
    const { doc } = mergeScene("", this.editor.getJSON() as DocNode);
    const steps = difference(doc.content ?? [], blocksOf(readScene(this.buffer.text()).doc));
    if (steps.length > 0) this.#replay(steps);
    this.#settle();
  }

  /** Does what others did. The caret stays in its block, also when another one is in its place. */
  #replay(steps: RichStepJSON[]): void {
    const { head, type } = this.editor.selection;
    const { block, index, start } = this.current();
    const [step] = steps as { stepType: string; from: number; to: number; slice?: { content: DocNode[] } }[];
    const first = step!.stepType === "replace" ? blockAt(this.blocks(), step!.from) : 0;
    this.editor.dispatch({ steps });
    const content = step!.slice?.content ?? [];
    if (step!.stepType !== "replace" || start < step!.from || start >= step!.to || content.length === 0) return;
    const at = Math.min(index - first, content.length - 1);
    const now = content[at]!;
    const from = step!.from + startOf(content, at);
    const text = textOf(now, from);
    if (type !== "text" || text === null || now.type !== block.type || now.type === "choice_block") {
      return this.#caret(now, from);
    }
    const place = Math.max(0, head! - (textOf(block, start) ?? start));
    this.editor.run(setTextSelection(text + carried(block, now, place)));
  }

  /** The text with this document in it. Remembers where its blocks are, and shows how deep they are. */
  #settle(): string {
    const doc = this.editor.getJSON() as DocNode;
    this.#written = this.editor.revision;
    const merged = mergeScene(this.buffer.text(), doc);
    this.#ranges = merged.ranges;
    let at = 0;
    const deep = (doc.content ?? []).flatMap((block, index) => {
      const from = at;
      at += sizeOf(block);
      const depth = Math.min(merged.depths[index] ?? 0, 4);
      return depth === 0 ? [] : [{ from, to: at, kind: "node" as const, attrs: { class: DEPTHS[depth]! } }];
    });
    this.editor.setDecorations("depth", deep);
    return merged.text;
  }

  // Places

  /** The block at the caret and where it starts. */
  current(): { block: DocNode; index: number; start: number } {
    const blocks = this.blocks();
    const selection = this.editor.selection;
    const index = blockAt(blocks, Math.min(selection.head ?? selection.anchor ?? 0, selection.anchor ?? 0));
    return { block: blocks[index]!, index, start: startOf(blocks, index) };
  }

  /** Where the caret is in the text. */
  place(): Position | null {
    const { index } = this.current();
    for (let at = Math.min(index, this.#ranges.length - 1); at >= 0; at -= 1) {
      const range = this.#ranges[at];
      if (range) return range.start;
    }
    return null;
  }

  /** Puts the caret in the block that is written at a place; its position. */
  goTo(at: Position): number {
    const blocks = this.blocks();
    const index = Math.min(blockWrittenAt(this.#ranges, at), blocks.length - 1);
    const start = startOf(blocks, index);
    this.#caret(blocks[index]!, start);
    return start;
  }

  /** Puts the caret in the block around a position, unless it is there. */
  attend(position: number | null): void {
    if (position === null) return;
    const blocks = this.blocks();
    const index = blockAt(blocks, position);
    if (index !== this.current().index) this.#caret(blocks[index]!, startOf(blocks, index));
  }

  /** Puts the caret in the block that starts at `start`. */
  goToStart(start: number): void {
    const block = this.editor.nodeAt(start) as DocNode | null;
    if (block) this.#caret(block, start);
  }

  /** Moves the block at the caret past its neighbor. */
  move(down: boolean): void {
    this.editor.run(command(down ? "moveBlockDown" : "moveBlockUp"));
    this.editor.focus();
  }

  #caret(block: DocNode, start: number): void {
    const text = textOf(block, start);
    this.editor.run(text === null ? setNodeSelection(start) : setTextSelection(text));
  }

  // Forms

  /** Says how a node's form opens. */
  form(at: () => number | null, open: () => void): () => void {
    const form = { at, open };
    this.#forms.add(form);
    return () => this.#forms.delete(form);
  }

  /** Opens the form of the node at a position, once it is drawn. */
  open(position: number): void {
    requestAnimationFrame(() => {
      for (const form of this.#forms) if (form.at() === position) return form.open();
    });
  }

  /** Opens the form of what the caret is in. */
  openCurrent(): void {
    const { block, start } = this.current();
    if (CARDS.has(block.type)) this.open(start);
    if (block.type === "dialogue_block") this.open(start + 1);
    if (block.type === "choice_block") {
      const option = this.editor.findParentNode("choice_option") as { pos: number; node: DocNode } | null;
      const content = option?.node.content ?? [];
      if (option && content.length > 0) this.open(option.pos + 1 + sizeOf(content[0]!));
    }
  }

  // Changes

  /** Writes blocks in place of the empty line at the caret, or below what is there; opens the first one's form. */
  insert(nodes: readonly DocNode[], options: { form?: boolean } = {}): void {
    const { block, start } = this.current();
    const end = start + sizeOf(block);
    const empty = block.type === "narration_block" && (block.content ?? []).length === 0;
    const from = empty ? start : end;
    this.editor.dispatch({ steps: [replace(from, end, nodes)] });
    const target = nodes[0]!;
    this.#caret(target, from);
    this.editor.focus();
    this.reveal(from);
    if (options.form) this.open(target.type === "dialogue_block" ? from + 1 : from);
  }

  /** Takes the block that starts at `start` away. */
  remove(start: number): void {
    const block = this.editor.nodeAt(start) as DocNode | null;
    if (block) this.editor.run(deleteRange({ from: start, to: start + sizeOf(block) }));
  }

  /** Writes the block that starts at `start` once more, below it. */
  duplicate(start: number): void {
    const block = this.editor.nodeAt(start) as DocNode | null;
    if (!block) return;
    // Two beats cannot have one id.
    const copy = block.attrs && "id" in block.attrs ? { ...block, attrs: { ...block.attrs, id: null } } : block;
    const at = start + sizeOf(block);
    this.editor.dispatch({ steps: [replace(at, at, [copy])] });
    this.#caret(copy, at);
  }

  /** `Rin: ` at the start of a line makes it Rin's, and a tag that is typed to its end becomes one. */
  #shape(): void {
    const { selection } = this.editor;
    const before = this.#typed;
    this.#typed = { start: -1, text: "" };
    if (selection.type !== "text" || selection.anchor !== selection.head || this.editor.composing) return;
    const head = selection.head!;
    const at = this.editor.resolve(head) as Resolved;
    if (!["narration_block", "line", "option_text"].includes(at.parent)) return;
    const text = this.editor.textBetween(at.start, head, "\n");
    this.#typed = { start: at.start, text };
    // Only when it was just typed, so that undoing it is not done over again.
    if (before.start !== at.start || text.length !== before.text.length + 1) return;
    if (at.parent === "narration_block" && text.endsWith(": ")) this.#speak(at.start - 1, text);
    else if (text.endsWith("}")) this.#tag(head, text);
  }

  #speak(start: number, typed: string): void {
    const parts = /^\*{0,2}([^*:()/]+?)\*{0,2}(?:\s*\(([^)]+)\)|\/(\S+))?\*{0,2}: $/.exec(typed);
    const who = parts && this.#who(parts[1]!);
    if (!parts || !who) return;
    const block = this.editor.nodeAt(start) as DocNode;
    const attrs = { speaker: who.name, expression: parts[2] ?? parts[3] ?? null };
    const line = { type: "line", content: without(block.content ?? [], typed.length) };
    const dialogue = { type: "dialogue_block", attrs: block.attrs, content: [{ type: "speaker", attrs }, line] };
    this.editor.dispatch({ steps: [replace(start, start + sizeOf(block), [dialogue])] });
    this.editor.run(setTextSelection(start + 3));
  }

  #who(name: string): CharacterCard | undefined {
    const wanted = name.trim().toLowerCase();
    const cast = this.studio.snapshot().characters;
    return cast.find(({ id, name, aliases }) => [id, name, ...aliases].some((known) => known.toLowerCase() === wanted));
  }

  #tag(head: number, text: string): void {
    const source = /(\{\{[^{}]+\}\}|\{[^{}]+\})$/.exec(text)?.[1];
    const tag = source && readTag(source);
    if (!tag) return;
    this.editor.dispatch({ steps: [replace(head - source.length, head, [tag])] });
  }

  // The clipboard: whole blocks travel as their script

  /** The first and the last selected block; `null` while less than a block is selected. */
  #span(): { from: number; to: number } | null {
    const { type, anchor = 0, head = anchor } = this.editor.selection;
    if (type === "text" && anchor === head) return null;
    const blocks = this.blocks();
    if (type === "all") return { from: 0, to: blocks.length - 1 };
    const [from, to] = [blockAt(blocks, Math.min(anchor, head)), blockAt(blocks, Math.max(anchor, head))];
    if (type === "node") return CARDS.has(blocks[from]!.type) ? { from, to: from } : null;
    return from === to ? null : { from, to };
  }

  #copy(cut: boolean): void {
    const span = this.#span();
    if (span === null) return;
    const blocks = this.blocks();
    const content = blocks.slice(span.from, span.to + 1);
    void Clipboard.writeText(mergeScene("", { type: "doc", content }).text);
    if (cut) this.editor.run(deleteRange({ from: startOf(blocks, span.from), to: startOf(blocks, span.to + 1) }));
  }

  /** Pasted script becomes blocks. Text within a line is left to the editor. */
  #paste(text: string): boolean {
    const lines = text.replaceAll("\r\n", "\n").trim();
    if (!/\n|^\s*(@\w|\*\*[^*]+\*\*.*:|## )/.test(lines)) return false;
    // Text before the first label is no script by itself.
    const { doc } = readScene(/^(---|## )/.test(lines) ? lines : `## pasted\n\n${lines}\n`);
    const skip = /^(---|## )/.test(lines) ? 0 : 1;
    const known = new Set(this.blocks().map((block) => block.attrs?.["id"]).filter(Boolean));
    const blocks = (doc.content ?? [])
      .slice(skip)
      .filter((block) => block.type !== "scene_header")
      .map((block) => (known.has(block.attrs?.["id"]) ? { ...block, attrs: { ...block.attrs, id: null } } : block));
    if (blocks.length === 0) return false;
    this.insert(blocks);
    return true;
  }
}

/** The node of an inline tag as it is written; `null` when it is none. */
export function readTag(source: string): DocNode | null {
  const { doc } = readScene(`## x\n\nx${source}x\n`);
  const inline = doc.content?.[1]?.content ?? [];
  return inline.length === 3 && inline[1]!.type === "tag" && doc.content![1]!.type === "narration_block" ? inline[1]! : null;
}
