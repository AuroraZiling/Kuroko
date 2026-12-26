import { Clipboard, type JSX, type Signal, signal } from "nsh";
import {
  command,
  createRichEditor,
  defineExtension,
  deleteRange,
  History,
  redo,
  richExtension,
  RichEditorPlugin,
  type RichEditorSession,
  type RichNodeViewProps,
  type RichStepJSON,
  setNodeSelection,
  setTextSelection,
  suggestion,
  toggleMark,
  TrailingNode,
  undo,
} from "nsh/base";
import { follow } from "kuroko-player-ui";
import { StudioScript } from "kuroko/studio";

import type { Buffer } from "../buffer";
import type { Landing, Point } from "../library/hand";
import { HEARD, hear } from "../library/hearing";
import { inPlaceOf, type Item, sourceOf, spaced } from "../library/items";
import { inDirective, itemIn, othersOf } from "../library/trying";
import { mergeScene, ownDirectives, readScene } from "../native/script";
import type { CharacterCard, DocNode, Json, Position, Range } from "../native/types";
import type { Mark } from "../places";
import type { Referent } from "../references";
import type { Studio } from "../studio";
import { once } from "../shell/hints";
import { focusNext, say } from "../ui";
import { t } from "../words";
import { firstTest, writeCondition } from "./conditions";
import { directiveName, inRow } from "./directives";
import { glance } from "./glance";
import { inStory } from "./passage";
import { gist, type Goal, Pasting } from "./pasting";
import {
  blockAt,
  blockWrittenAt,
  CARDS,
  carried,
  difference,
  lineOfOption,
  optionAtLine,
  replace,
  sizeOf,
  sizeOfAll,
  startOf,
  textOf,
  without,
} from "./document";

/** How long the writer rests before the text is written. */
const REST_MS = 80;

type Spec = Record<string, unknown>;
const SCHEMA = StudioScript.schema() as unknown as { nodes: [string, Spec][]; marks: [string, Spec][] };

/** What is in a condition begins a step further in than that does. */
const STEPS = ["", "ml-4", "ml-8", "ml-12", "ml-16"];
/** Where the line down from a condition is, from where its block begins: under its sign. */
const GUIDE = 15;
/** Where the way to another option is, from the left and the lower edge of a menu. */
const MORE = { left: 8, up: 36 };
/** How far the last of that line goes into the row that ends the condition. */
const INTO_END = 3;
/** What makes, divides and ends a condition. */
const BRANCHES = ["if", "elif", "else", "endif"];

/** What draws the nodes that are not text. */
export type Views = { [node: string]: (visual: Visual) => (props: RichNodeViewProps) => JSX.Element };

interface Resolved {
  depth: number;
  start: number;
  end: number;
  parent: string;
}

/** Something in the script that the game knows more about. */
interface Mention {
  at: () => number | null;
  about: () => Referent;
  open: () => void;
}

/** The menus that typing opens. */
export const TRIGGERS = [
  { key: "slash", char: "/", startOfLine: true, allowSpaces: true },
  { key: "at", char: "@", startOfLine: true },
  { key: "face", char: "(", startOfLine: true },
  { key: "tag", char: "{", anyPrefix: true },
] as const;
export type Trigger = (typeof TRIGGERS)[number]["key"];

const none: DocNode = { type: "narration_block" };
export const card = (source: string): DocNode => ({
  type: source.startsWith("@call") ? "call_block" : "directive_card",
  attrs: { source },
});
export const emptyOption = (): DocNode => ({
  type: "choice_option",
  content: [{ type: "option_text" }, { type: "option_effect" }],
});

/** Words that lead to an entry of the glossary. */
export const termTag = (key: string, words: string): string => `{term:${key}|${words}}`;

/** A change that is taken back by itself, however soon it comes after the one before. */
const APART = { "closeHistory$": true };

/** What the usual keys do to the selected words. */
const MARK_KEYS: { [key: string]: string } = { "Mod-b": "bold", "Mod-i": "italic" };

const written = (block: DocNode): string => String(block.attrs?.["source"] ?? "");
/** Whether a block makes, divides or ends a condition. */
const isBranch = (block: DocNode): boolean => block.type === "directive_card" && BRANCHES.includes(directiveName(written(block)));

/** Whether a block is drawn in a row with its neighbors. */
export const isChip = (block: DocNode): boolean =>
  (block.type === "directive_card" || block.type === "call_block") && inRow(written(block));

/** What a block says, in a few words, and who does. */
function inShort(node: DocNode): string {
  const speaker = node.type === "dialogue_block" ? `${String(node.content![0]!.attrs?.["speaker"] ?? "")}: ` : "";
  return `${speaker}${gist(node)}`;
}

/** A line of a text that may begin with who says it. */
const NAMED = /^\s*(?:[^\s:：「『【\[][^:：「『\n]{0,23}[:：「『]|【[^】\n]+】)\s*\S/m;

export interface Rect extends Point {
  width: number;
  height: number;
}

/** Where something would land: a bar between two things, or a frame around one. */
export interface Aim extends Rect {
  around?: boolean;
}

/** A place among the cards of a row. */
interface InRow {
  /** Where the card starts that would follow. */
  at: number;
  bar: Rect;
  /** The card under the pointer. */
  card: { start: number; frame: Rect } | null;
}

/** What of a line's edge is still beside it. */
const BESIDE = 9;
/** How far the ends of a card in a row reach: there, the place beside it is meant and not the card. */
const ENDS = 10;

/** Where something of the lists goes. */
type Target = { aim: Aim | null; says?: string } & (
  | { into: "between"; at: number; node: DocNode }
  | { into: "card"; start: number; source: string }
  | { into: "line"; start: number; item: Item }
  | { into: "words"; at: number; tag: string }
);

/** A row of cards that is drawn: where it starts, and where its cards are in it. */
export interface DrawnRow {
  at: () => number | null;
  cards: () => readonly Rect[];
}

/** A place between two blocks: where a new one would start, and how far down the page that is. */
export interface Gap {
  at: number;
  y: number;
}

/** What stands together in the document. */
interface Layout {
  revision: number;
  blocks: DocNode[];
  /** The cards of each row, by where it starts. */
  rows: Map<number, readonly string[]>;
  /** Each menu: where it starts, and where what its last option does does. */
  menus: { start: number; last: number }[];
  /** The lines of each condition: where the `@if` starts, what divides it, and its `@endif`. */
  conditions: number[][];
  /** The `@if` that each `@endif` is the end of, by where that starts. */
  ends: Map<number, string>;
  /** The options that are taken when the time of their menu is over, by where what they do starts, and that time. */
  fallbacks: Map<number, string>;
}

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
  /** The card that a jump led to. Until something else is chosen the way back is nearer than another place in its row. */
  #ledTo: number | null = null;
  readonly #brought = () => this.#ledTo !== null && this.#ledTo === this.#card();
  /** The keys that take back, or do again, while files of the game go with the script. */
  readonly #undoes = new RichEditorPlugin("undoes");
  readonly #redoes = new RichEditorPlugin("redoes");
  /** Tab, after the menus have had it. */
  readonly #tabs = new RichEditorPlugin("speakers");
  #layout: Layout | null = null;
  /** Changes when other cards or options stand together. */
  readonly structure: Signal<string> = signal("");
  /** Where the block starts that is selected whole. */
  readonly picked: Signal<number | null> = signal<number | null>(null);
  readonly rows = new Set<DrawnRow>();
  /** What is being dragged, and where to. */
  readonly carried: Signal<(Point & { text: string }) | null> = signal<(Point & { text: string }) | null>(null);
  /** Where what is dragged would land, in the content's points. */
  readonly aimed: Signal<Aim | null> = signal<Aim | null>(null);
  #liftedCard = false;
  #target: Target | null = null;
  /** The start of the line at the caret, as it was after the last change. */
  #typed = { start: -1, text: "" };
  /** Looks at what a menu is at, or listens to it. Whether there is anything. */
  audition: () => boolean = () => false;
  readonly #records = new Set<Mention>();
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
        .filter(([keystroke]) => /^(mod|alt)\+/.test(keystroke))
        // As ProseMirror writes them: `Mod-Shift-m`.
        .map(([keystroke, run]) => [
          keystroke.replace("mod+", "Mod-").replace("alt+", "Alt-").replace("shift+", "Shift-").replace("left", "ArrowLeft").replace("right", "ArrowRight"),
          run,
        ]),
    );
    this.#keys
      .captureKeys([...new Set(["Mod-Enter", "Alt-Enter", "Mod-Shift-i", ...Object.keys(MARK_KEYS), ...window.keys()])], (key) => {
        const mark = MARK_KEYS[key];
        // A card changes places with its neighbor in the row.
        if (key.startsWith("Alt-Arrow") && this.picked() !== null && !this.#brought()) this.moveInRow(key === "Alt-ArrowRight");
        else if (mark !== undefined && this.marking()) this.editor.run(toggleMark(mark));
        else if (key === "Mod-Enter") this.openCurrent();
        else if (key === "Alt-Enter") this.audition() || this.preview(this.current().start);
        else if (key === "Mod-Shift-i") this.lookUp();
        else window.get(key)?.();
      })
      .handlePaste((_slice, { text }) => this.#paste(text));
    this.#keys.capturing = true;
    this.#blockKeys.captureKeys(["Mod-c", "Mod-x", "Enter"], (key) => {
      if (key !== "Enter") return this.#copy(key === "Mod-x");
      if (this.editor.selection.type !== "node") return false;
      this.openCurrent();
    });
    for (const [again, keys] of [[false, this.#undoes], [true, this.#redoes]] as const) {
      keys.captureKeys(again ? ["Mod-Shift-z", "Mod-y"] : ["Mod-z"], () => {
        // What was typed last goes first.
        this.write();
        if (studio.joined(again)) studio.retrace(again);
        else this.retrace(again);
      });
    }
    let leaving = false;
    this.#tabs.captureKeys(["Tab", "Shift-Tab", "Escape"], (key) => {
      // Escape, then Tab: the way out of the editor.
      const out = leaving;
      leaving = key === "Escape";
      return !leaving && !out && this.#nextSpeaker(key === "Tab");
    });
    this.#tabs.capturing = true;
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
            this.#undoes,
            this.#redoes,
            ...TRIGGERS.map((trigger) => suggestion({ ...trigger, captureKeys: ["ArrowUp", "ArrowDown", "Enter", "Tab"] })),
            this.#tabs,
          ],
        }),
      ],
      doc: { type: "doc", content: blocksOf(readScene(buffer.text()).doc) },
    });
    this.revision = signal(this.editor.revision);
    this.structure.set(this.#shapeOf());
    this.#settle();
    // The caret waits in the first line and not on the title.
    const blocks = this.blocks();
    const first = blocks.findIndex(({ type }) => type === "narration_block" || type === "dialogue_block");
    if (first >= 0) this.#caret(blocks[first]!, startOf(blocks, first));
    this.editor.on("revision", ({ revision }) => {
      this.#blockKeys.capturing = this.#span() !== null;
      this.picked.set(this.#card());
      this.revision.set(revision);
      this.look();
    });
    this.editor.on("update", () => {
      // The cards are told where they are now before the next frame, and not at once.
      requestAnimationFrame(() => this.structure.set(this.#shapeOf()));
      this.#shape();
      clearTimeout(this.#rest);
      this.#rest = setTimeout(() => this.write(), REST_MS);
    });
    this.editor.on("blur", () => studio.save(buffer.file));
    this.editor.on("selectionUpdate", () => {
      if (!this.#brought()) this.#ledTo = null;
    });
    // Other lines of the text are directives now, or no longer.
    follow(ownDirectives, () => {
      this.write();
      this.#behind = true;
      if (this.shown()) this.catchUp();
    });
    buffer.writers.add(this.#writer);
    this.#unwatch = buffer.watch(() => {
      if (buffer.origin === "visual") return;
      this.#behind = true;
      if (this.shown()) this.catchUp();
    });
  }

  blocks(): DocNode[] {
    return this.#laidOut().blocks;
  }

  /** The document as it is now, read once for each change. */
  #laidOut(): Layout {
    const { revision } = this.editor;
    if (this.#layout?.revision === revision) return this.#layout;
    const blocks = (this.editor.getJSON() as DocNode).content ?? [];
    const rows = new Map<number, string[]>();
    const menus: Layout["menus"] = [];
    const fallbacks = new Map<number, string>();
    const conditions: number[][] = [];
    const ends = new Map<number, string>();
    let open: { source: string; lines: number[] }[] = [];
    let row: string[] | null = null;
    let at = 0;
    for (const block of blocks) {
      // Nothing that is left open goes on into the next part.
      if (block.type === "label_heading") open = [];
      if (isBranch(block)) {
        const name = directiveName(written(block));
        if (name === "if") {
          open.push({ source: written(block), lines: [] });
          conditions.push(open.at(-1)!.lines);
        }
        open.at(-1)?.lines.push(at);
        if (name === "endif") {
          const ended = open.pop();
          if (ended) ends.set(at, ended.source);
        }
      }
      if (!isChip(block)) row = null;
      else if (row === null) rows.set(at, (row = [written(block)]));
      else row.push(written(block));
      const timeout = block.attrs?.["timeout"];
      if (block.type === "choice_block" && typeof timeout === "string") {
        const options = block.content ?? [];
        // The first one, where none is chosen for it.
        const taken = Math.max(0, options.findIndex(({ attrs }) => attrs?.["fallback"] === true));
        const words = options[taken]?.content?.[0];
        if (words) fallbacks.set(at + 2 + sizeOfAll(options.slice(0, taken)) + sizeOf(words), timeout);
      }
      const start = at;
      at += sizeOf(block);
      // Before the ends of the menu, of its option and of what that does.
      if (block.type === "choice_block") menus.push({ start, last: at - 3 });
    }
    this.#layout = { revision, blocks, rows, menus, conditions, ends, fallbacks };
    return this.#layout;
  }

  #shapeOf(): string {
    const { blocks, rows, conditions, ends } = this.#laidOut();
    const menus = blocks.filter(({ type }) => type === "choice_block");
    const options = menus.map(({ content }) => content?.length);
    const limits = menus.map(({ attrs, content }) => [attrs?.["timeout"], content?.findIndex((option) => option.attrs?.["fallback"] === true)]);
    return JSON.stringify([[...rows.values()], options, limits, conditions.map((lines) => lines.length), [...ends.values()]]);
  }

  /** The cards of the row that starts at `start`; `null` for a card within one. */
  row(start: number | null): readonly string[] | null {
    this.structure();
    return start === null ? null : (this.#laidOut().rows.get(start) ?? null);
  }

  /** How long the player has before the option is taken whose doing starts at `start`; `null` for one that has to be chosen. */
  takenAfter(start: number | null): string | null {
    this.structure();
    return start === null ? null : (this.#laidOut().fallbacks.get(start) ?? null);
  }

  /** The `@if` whose lines end at `start`. */
  endOf(start: number | null): string | null {
    this.structure();
    return start === null ? null : (this.#laidOut().ends.get(start) ?? null);
  }

  // The margin

  /** A block as it is on the page: with the row it is in, for a card. */
  #around(index: number): { first: number; last: number } {
    const blocks = this.blocks();
    let [first, last] = [index, index];
    if (isChip(blocks[index]!)) {
      while (first > 0 && isChip(blocks[first - 1]!)) first -= 1;
      while (last < blocks.length - 1 && isChip(blocks[last + 1]!)) last += 1;
    }
    return { first, last };
  }

  /** Where another option can be added to each menu, below its last one. */
  menus(): (Point & { last: number })[] {
    return this.#laidOut().menus.flatMap(({ start, last }) => {
      const rect = this.editor.nodeRect(start) as Rect | null;
      return rect ? [{ x: rect.x + MORE.left, y: rect.y + rect.height - MORE.up, last }] : [];
    });
  }

  /** Where the condition's lines go down in the margin, in the content's points. */
  guides(): Rect[] {
    return this.#laidOut().conditions.flatMap((lines) =>
      lines.slice(1).flatMap((next, index) => {
        const [from, to] = [this.editor.nodeRect(lines[index]!) as Rect | null, this.editor.nodeRect(next) as Rect | null];
        // One that is far away is not laid out: what is seen of its line comes from the other.
        const y = from ? from.y + from.height : 0;
        const end = to ? to.y + (index === lines.length - 2 ? INTO_END : 0) : y;
        return (from ?? to) && end > y ? [{ x: (from ?? to)!.x + GUIDE, y, width: 2, height: end - y }] : [];
      }),
    );
  }

  /** How far down the page the line is that the stage shows; `null` where that is not on it. */
  staged(): number | null {
    const on = this.studio.staging();
    if (on === null || on.file !== this.buffer.file || !this.studio.staged()) return null;
    const blocks = this.blocks();
    const index = Math.min(blockWrittenAt(this.#ranges, on.at), blocks.length - 1);
    return (this.editor.nodeRect(startOf(blocks, index)) as Rect | null)?.y ?? null;
  }

  /** The place above or below the block `index`; `null` where nothing can stand. */
  gap(index: number, below: boolean): Gap | null {
    const blocks = this.blocks();
    const { first, last } = this.#around(index);
    const to = below ? last + 1 : first;
    const rect = this.editor.nodeRect(startOf(blocks, first)) as Rect | null;
    if (rect === null || inStory(blocks, to) !== to || blocks[first]!.type === "scene_header") return null;
    return { at: startOf(blocks, to), y: below ? rect.y + rect.height : rect.y };
  }

  /** The place below the block at the caret. */
  gapBelow(): Gap | null {
    return this.gap(this.current().index, true);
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

  /** Whether what is taken back next, or done again, is not of the script alone. */
  join(back: boolean, forth: boolean): void {
    this.#undoes.capturing = back;
    this.#redoes.capturing = forth;
  }

  /** Takes the last change back, or does it again, and writes that at once. */
  retrace(again: boolean): void {
    this.catchUp();
    this.editor.run(again ? redo() : undo());
    this.write();
  }

  /** Does what others did. The caret stays in its block, also when another one is in its place. */
  #replay(steps: RichStepJSON[]): void {
    const { head, type } = this.editor.selection;
    const { block, index, start } = this.current();
    const [step] = steps as { stepType: string; from: number; to: number; slice?: { content: DocNode[] } }[];
    const first = step!.stepType === "replace" ? blockAt(this.blocks(), step!.from) : 0;
    this.editor.dispatch({ steps, meta: APART });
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
    const merged = mergeScene(this.buffer.text(), doc);
    this.#ranges = merged.ranges;
    let at = 0;
    const deep = (doc.content ?? []).flatMap((block, index) => {
      const from = at;
      at += sizeOf(block);
      const depth = Math.min(merged.depths[index] ?? 0, 4);
      return depth === 0 ? [] : [{ from, to: at, kind: "node" as const, attrs: { class: STEPS[depth] } }];
    });
    this.editor.setDecorations("depth", deep);
    // How deep they are shown is no change of the page.
    this.#written = this.editor.revision;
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
    const { block, index } = this.current();
    for (let at = Math.min(index, this.#ranges.length - 1); at >= 0; at -= 1) {
      const range = this.#ranges[at];
      if (!range) continue;
      if (at !== index || block.type !== "choice_block") return range.start;
      const lines = this.buffer.text().split("\n");
      return { line: lineOfOption(lines, range.start.line, this.#option()), column: range.start.column };
    }
    return null;
  }

  /** The same, and exactly where in the block. */
  caret(): { at: Position; mark: Mark } | null {
    const at = this.place();
    if (at === null) return null;
    const { start } = this.current();
    const { anchor, head } = this.editor.selection;
    return { at, mark: { mode: "visual", head: (head ?? start) - start, anchor: (anchor ?? start) - start, lines: 0, top: null } };
  }

  /**
   * Puts the caret where somebody was before: exactly where they were, if they say so, and otherwise in the block that is
   * written there, unless it is in that already. The start of the block.
   */
  comeBack(at: Position, mark: Mark | null): number {
    const now = this.place();
    if (mark?.mode !== "visual" && now?.line === at.line && now.column === at.column) return this.current().start;
    const start = this.goTo(at);
    // A card is selected whole.
    if (mark?.mode === "visual" && this.editor.selection.type !== "node") this.editor.run(setTextSelection(start + mark.anchor, start + mark.head));
    return start;
  }

  /** Which option of its menu the caret is in. */
  #option(): number {
    const { block, start } = this.current();
    const inside = (this.editor.selection.anchor ?? 0) - start - 1;
    return Math.max(0, blockAt(block.content ?? [], inside));
  }

  /** Puts the caret in the block that is written at a place; its position. */
  goTo(at: Position): number {
    const blocks = this.blocks();
    const index = Math.min(blockWrittenAt(this.#ranges, at), blocks.length - 1);
    const block = blocks[index]!;
    const start = startOf(blocks, index);
    const range = this.#ranges[index];
    if (block.type === "choice_block" && range) {
      const option = optionAtLine(this.buffer.text().split("\n"), range.start.line, at.line);
      const before = sizeOfAll((block.content ?? []).slice(0, option));
      this.editor.run(setTextSelection(start + 3 + before));
    } else {
      this.#caret(block, start);
    }
    return start;
  }

  /** Selects the card that starts at `start`, for the keys that follow. */
  choose(start: number | null): void {
    if (start === null) return;
    if (this.picked() !== start) this.goToStart(start);
    this.#ledTo = null;
    this.editor.focus();
  }

  /** Puts the caret at the end of the option whose doing starts at `effect`. */
  chooseOption(effect: number | null): void {
    if (effect === null) return;
    this.editor.run(setTextSelection(effect - 1));
    this.editor.focus();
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

  /** A jump led to what is at the caret now. */
  led(): void {
    this.#ledTo = this.#card();
  }

  /** Where the card is that is chosen as a whole, in this moment. */
  #card(): number | null {
    const { type, anchor } = this.editor.selection;
    return type === "node" ? (anchor ?? null) : null;
  }

  /** Moves the card at the caret past its neighbor in the row. */
  moveInRow(right: boolean): void {
    this.editor.run(command(right ? "moveCardRight" : "moveCardLeft"));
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

  /** Goes into the form of what the caret is in: the details below the stage, or a popup while those are hidden. */
  openCurrent(): void {
    // The form is of what the text has at the caret.
    this.write();
    this.look();
    const { block, start } = this.current();
    if (this.studio.staged()) return this.studio.toDetails();
    if (CARDS.has(block.type)) this.#open(start);
    if (block.type === "dialogue_block") this.#open(start + 1);
    if (block.type === "choice_block") {
      const option = this.editor.findParentNode("choice_option") as { pos: number; node: DocNode } | null;
      const content = option?.node.content ?? [];
      if (option && content.length > 0) this.#open(option.pos + 1 + sizeOf(content[0]!));
    }
  }

  #open(position: number): void {
    focusNext();
    for (const form of this.#forms) if (form.at() === position) return form.open();
  }

  // What the script speaks of

  /** Says what a node of the script is about, and how that is shown beside it. */
  record(record: Mention): () => void {
    this.#records.add(record);
    return () => this.#records.delete(record);
  }

  /** What there is to look up at the caret: the word that it is at, or else whoever says the line. */
  #recordAt(): Mention | null {
    const { index, start, block } = this.current();
    const end = start + sizeOf(block);
    const head = this.editor.selection.head ?? start;
    const here = [...this.#records].flatMap((record) => {
      const at = record.at();
      return at !== null && at >= start && at < end ? [{ record, at }] : [];
    });
    const near = here.filter(({ at }) => at !== start + 1 || index < 0 || block.type !== "dialogue_block").sort((one, other) => Math.abs(one.at - head) - Math.abs(other.at - head))[0];
    const speaker = here.find(({ at }) => at === start + 1);
    return (near !== undefined && (speaker === undefined || Math.abs(near.at - head) <= 1) ? near : (speaker ?? near))?.record ?? null;
  }

  /** What is looked up at the caret; `null` where there is nothing. */
  recorded(): Referent | null {
    return this.#recordAt()?.about() ?? null;
  }

  /** Shows what is known of it, beside it. The caret stays. Whether there is anything. */
  lookUp(): boolean {
    const record = this.#recordAt();
    record?.open();
    return record !== null;
  }

  // Changes

  /** Writes blocks in place of the empty line at the caret, or below what is there, and goes to the first one. */
  insert(nodes: readonly DocNode[]): void {
    const { block, start, index } = this.current();
    const blocks = this.blocks();
    const empty = block.type === "narration_block" && (block.content ?? []).length === 0;
    const below = nodes[0]!.type === "label_heading" ? index + 1 : inStory(blocks, index + 1);
    const end = startOf(blocks, below);
    this.#put(empty && below === index + 1 ? start : end, end, nodes);
  }

  /** Writes blocks at a place between two others, and goes to the first one. */
  insertAt(at: number, nodes: readonly DocNode[]): void {
    this.#put(at, at, nodes);
  }

  #put(from: number, to: number, nodes: readonly DocNode[]): void {
    this.editor.dispatch({ steps: [replace(from, to, nodes)], meta: APART });
    this.#caret(nodes[0]!, from);
    this.editor.focus();
    this.reveal(from);
  }

  /** Takes the block that starts at `start` away; with a line that starts or ends a condition, all its lines. */
  remove(start: number): void {
    this.editor.run(command("removeBlock", start));
    this.editor.focus();
  }

  /** Writes the card that starts at `start` anew. */
  rewrite(start: number, source: string): void {
    this.change(start, { source });
    this.write();
    this.look();
  }

  /** The block that starts at `start`; `null` where the text has become shorter than that. */
  blockAt(start: number | null): DocNode | null {
    const blocks = this.blocks();
    return start === null || start >= startOf(blocks, blocks.length) ? null : (this.editor.nodeAt(start) as DocNode | null);
  }

  /** The card that starts at `start`, as it is written; `null` where there is none. */
  sourceAt(start: number | null): string | null {
    const node = this.blockAt(start);
    return node !== null && CARDS.has(node.type) ? written(node) : null;
  }

  /** What of the library the block at `start` shows or plays: a card its file, a line its voice. */
  itemAt(start: number | null): Item | null {
    const source = this.sourceAt(start);
    if (source !== null) return itemIn(this.studio, source);
    const voice = this.blockAt(start)?.content?.find(({ type }) => type === "speaker")?.attrs?.["voice"];
    return typeof voice === "string" && voice !== "" ? { kind: "voice", key: voice } : null;
  }

  /** Shows the card at `start` large, or plays it; a line is heard. Whether there is anything to look at or to listen to. */
  preview(start: number | null): boolean {
    const source = this.sourceAt(start);
    const item = this.itemAt(start);
    if (item === null) return false;
    const among = () => othersOf(this.studio, item);
    if (HEARD.includes(item.kind) && hear(this.studio, item, { again: item.kind === "se", line: source ?? "", among })) return true;
    if (source === null) return false;
    this.studio.viewer.show(item, among, "alone", inDirective(this.studio, source, () => this.sourceAt(start), (next) => this.rewrite(start!, next)));
    return true;
  }

  /** Gives a node other attributes. */
  change(start: number, attrs: { [name: string]: Json }): void {
    const steps = Object.entries(attrs).map(([attr, value]) => ({ stepType: "attr", pos: start, attr, value }));
    this.editor.dispatch({ steps, meta: APART });
  }

  /** Puts the block that starts at `start` into a condition, and goes to what that asks. */
  wrap(start: number): void {
    const block = this.editor.nodeAt(start) as DocNode | null;
    if (!block) return;
    const test = firstTest(this.studio.snapshot());
    const condition = test === null ? "true" : writeCondition({ any: false, tests: [test] });
    const end = start + sizeOf(block);
    this.editor.dispatch({ steps: [replace(end, end, [card("@endif")]), replace(start, start, [card(`@if ${condition}`)])] });
    this.choose(start);
    this.openCurrent();
  }

  /** Adds an option below the one whose doing starts at `effect`. */
  addOption(effect: number): void {
    const at = effect + 2;
    this.editor.dispatch({ steps: [replace(at, at, [emptyOption()])] });
    this.editor.run(setTextSelection(at + 2));
    this.editor.focus();
  }

  /** Takes the option away whose doing starts at `effect`, and the menu with its last one. */
  removeOption(effect: number): void {
    const { pos, node } = this.editor.findParentNode("choice_option", effect) as { pos: number; node: DocNode };
    const menu = this.editor.findParentNode("choice_block", effect) as { pos: number; node: DocNode };
    if (menu.node.content?.length === 1) return this.remove(menu.pos);
    this.editor.run(deleteRange({ from: pos, to: pos + sizeOf(node) }));
    this.editor.focus();
  }

  // Who says a line

  /** Tab in a line: the next one who may say it. Whether there is one. */
  #nextSpeaker(forth: boolean): boolean {
    const { type, anchor, head } = this.editor.selection;
    const { block, index, start } = this.current();
    const cast = this.studio.snapshot().characters;
    const line = block.type === "narration_block" || block.type === "dialogue_block";
    if (type !== "text" || anchor !== head || !line || cast.length === 0) return false;
    const now = block.type === "dialogue_block" ? String(block.content![0]!.attrs?.["speaker"] ?? "") : null;
    const turns = [null, ...this.likely(index).map(({ name }) => name)];
    const at = turns.indexOf(now === null ? null : (this.#who(now)?.name ?? now));
    const next = at < 0 ? 1 : (at + (forth ? 1 : turns.length - 1)) % turns.length;
    this.say(start, turns[next]!);
    return true;
  }

  /** The cast, those first who are likely to speak at a block: whoever is talking with the last one. */
  likely(index: number): CharacterCard[] {
    const recent = new Set<CharacterCard>();
    for (const block of this.blocks().slice(0, index).reverse()) {
      if (block.type !== "dialogue_block") continue;
      const who = this.#who(String(block.content![0]!.attrs?.["speaker"] ?? ""));
      if (who) recent.add(who);
      if (recent.size === 2) break;
    }
    const [last, other] = [...recent];
    const first = [other, last].filter((who) => who !== undefined);
    return [...new Set([...first, ...this.studio.snapshot().characters])];
  }

  /** Has somebody say the line that starts at `start`; nobody for `null`. The caret stays in its words. */
  say(start: number, name: string | null, expression: string | null = null): void {
    const block = this.editor.nodeAt(start) as DocNode;
    const said = block.type === "dialogue_block";
    if (said && name !== null) {
      const same = this.#who(String(block.content![0]!.attrs?.["speaker"] ?? ""))?.name === name;
      return this.change(start + 1, same ? { expression } : { speaker: name, display_as: null, expression });
    }
    if (said === (name !== null)) return;
    const words = (said ? block.content![1]!.content : block.content) ?? [];
    const line = words.length > 0 ? { type: "line", content: words } : { type: "line" };
    const next =
      name === null
        ? { type: "narration_block", attrs: block.attrs, ...(words.length > 0 ? { content: words } : {}) }
        : { type: "dialogue_block", attrs: block.attrs, content: [{ type: "speaker", attrs: { speaker: name, expression } }, line] };
    const head = this.editor.selection.head!;
    this.editor.dispatch({ steps: [replace(start, start + sizeOf(block), [next])] });
    // Past the speaker, and the start of the line.
    this.editor.run(setTextSelection(head + (name === null ? -2 : 2)));
  }

  // Several lines at once

  /** The lines that are selected, by where they are among the blocks: that at the caret, while no more are. */
  lines(): { from: number; to: number; blocks: DocNode[] } {
    const blocks = this.blocks();
    const { index } = this.current();
    const { from, to } = this.#span() ?? { from: index, to: index };
    const first = blocks[from]?.type === "scene_header" && to > from ? from + 1 : from;
    return { from: first, to, blocks: blocks.slice(first, to + 1) };
  }

  /** Which block starts at `start`. */
  indexAt(start: number): number {
    return blockAt(this.blocks(), start);
  }

  /** Has somebody say every line that is selected, or nobody. It is one change, and they stay selected. */
  sayAll(name: string | null): void {
    this.#relines((block) => {
      if (block.type !== "narration_block" && block.type !== "dialogue_block") return block;
      const said = block.type === "dialogue_block";
      const words = (said ? block.content![1]!.content : block.content) ?? [];
      const inside = words.length > 0 ? { content: words } : {};
      if (name === null) return { type: "narration_block", attrs: block.attrs, ...inside };
      if (!said && words.length === 0) return block;
      const before = said ? block.content![0]!.attrs : undefined;
      const same = said && this.#who(String(before?.["speaker"] ?? ""))?.name === name;
      return same ? block : { type: "dialogue_block", attrs: block.attrs, content: [{ type: "speaker", attrs: { speaker: name, expression: null } }, { type: "line", ...inside }] };
    });
  }

  /** Has everybody who says a selected line, and can look like that, look like that. */
  lookAll(expression: string | null): void {
    this.#relines((block) => {
      if (block.type !== "dialogue_block") return block;
      const [speaker, ...rest] = block.content!;
      const who = this.#who(String(speaker!.attrs?.["speaker"] ?? ""));
      if (expression !== null && !(expression in (who?.expressions ?? {}))) return block;
      return { ...block, content: [{ ...speaker!, attrs: { ...speaker!.attrs, expression } }, ...rest] };
    });
  }

  #relines(change: (block: DocNode) => DocNode): void {
    const all = this.blocks();
    const { from, to, blocks } = this.lines();
    const next = blocks.map(change);
    if (next.every((block, index) => block === blocks[index])) return;
    const [start, end] = [startOf(all, from), startOf(all, to + 1)];
    this.editor.dispatch({ steps: [replace(start, end, next)], meta: APART });
    const last = start + startOf(next, next.length - 1);
    const [one, other] = [textOf(next[0]!, start), textOf(next.at(-1)!, last)];
    if (one !== null && other !== null) this.editor.run(from === to ? setTextSelection(one) : setTextSelection(one, last + sizeOf(next.at(-1)!) - (next.at(-1)!.type === "dialogue_block" ? 2 : 1)));
    this.editor.focus();
    this.write();
  }

  /** Shows what the selected lines would be as something else, for the writer to say so. */
  convert(becomes: "dialogue" | "choice"): void {
    const { from, blocks } = this.lines();
    const start = startOf(this.blocks(), from);
    const was = JSON.stringify(blocks);
    const own = blocks.map(({ attrs }) => attrs?.["id"]).filter((id): id is string => typeof id === "string");
    const goal: Goal = {
      file: this.buffer.file,
      own,
      instead: true,
      put: (next) => {
        this.catchUp();
        const now = this.blocks();
        const at = now.findIndex((_, index) => startOf(now, index) === start);
        if (at === -1 || JSON.stringify(now.slice(at, at + blocks.length)) !== was) {
          say({ kind: "problem", title: t("The lines were not changed"), detail: t("Something else has changed them meanwhile. Select them again.") });
          return false;
        }
        this.#put(start, start + sizeOfAll(blocks), next);
        this.write();
        return true;
      },
    };
    const { text } = mergeScene("", { type: "doc", content: blocks });
    this.studio.pasting.set(new Pasting(this.studio, text, goal, becomes));
  }

  // Dragging

  /** Picks the block up that starts at `start`. */
  lift(start: number, page: Point): void {
    const node = this.editor.nodeAt(start) as DocNode | null;
    if (!node) return;
    this.#liftedCard = isChip(node);
    const words = this.#liftedCard ? glance(this.studio, written(node)).words : inShort(node).slice(0, 80);
    this.carried.set({ ...page, text: words || t("An empty line") });
    this.editor.dragBlock(start, { ...page });
  }

  carry(page: Point): void {
    const carried = this.carried();
    if (carried === null) return;
    this.carried.set({ ...page, text: carried.text });
    this.editor.dragTo({ ...page });
    if (this.#liftedCard) this.#aim(page);
  }

  letGo(): void {
    if (this.carried() === null) return;
    this.editor.endDrag();
    this.carried.set(null);
    if (this.aimed() !== null) this.editor.run(command("aimDrop", null));
    this.aimed.set(null);
  }

  /** Shows the place among the cards of a row that the pointer is at. */
  #aim(page: Point): void {
    const place = this.#inRow(page);
    if (place !== null || this.aimed() !== null) this.editor.run(command("aimDrop", place?.at ?? null));
    this.aimed.set(place?.bar ?? null);
  }

  /** The place among the cards of a row that is at a point. */
  #inRow({ x, y }: Point): InRow | null {
    for (const row of this.rows) {
      const start = row.at();
      const page = start === null ? null : (this.editor.pageNodeRect(start) as Rect | null);
      if (start === null || !page || y < page.y || y >= page.y + page.height) continue;
      const cards = row.cards();
      const [left, top] = [x - page.x, y - page.y];
      let index = cards.findIndex((card) => top < card.y + card.height && (top < card.y || left < card.x + card.width / 2));
      if (index < 0) index = cards.length;
      const before = cards[index - 1];
      const beside = before && top < before.y + before.height + 2 ? before : null;
      const next = cards[index] ?? before!;
      const at = beside ? beside.x + beside.width + 1 : next.x - 3;
      const content = this.editor.nodeRect(start) as Rect;
      const { y: line, height } = beside ?? next;
      // At its ends, a place beside a card is meant.
      const under = cards.findIndex(
        ({ x, y, width, height }) =>
          left >= x + Math.min(ENDS, width / 4) &&
          left < x + width - Math.min(ENDS, width / 4) &&
          top >= y &&
          top < y + height,
      );
      const card = cards[under];
      return {
        at: start + index,
        bar: { x: content.x + at, y: content.y + line, width: 2, height },
        card: card ? { start: start + under, frame: { ...card, x: content.x + card.x, y: content.y + card.y } } : null,
      };
    }
    return null;
  }

  // What comes out of the lists

  /** Shows where `item` would go at a point, and says what it would do there. */
  over(item: Item, page: Point): Landing {
    this.#target = this.#targetAt(item, page);
    this.aimed.set(this.#target.aim);
    return { lands: true, says: this.#target.says };
  }

  /** It went away again. */
  leaveOver(): void {
    this.#target = null;
    this.aimed.set(null);
  }

  /** Puts `item` where it was shown to go. The caret goes there too. */
  drop(item: Item): void {
    const target = this.#target;
    this.leaveOver();
    if (target === null) return;
    switch (target.into) {
      case "between":
        this.editor.dispatch({ steps: this.#cardAt(target.at, target.node) });
        this.choose(target.at);
        break;
      case "card":
        this.change(target.start, { source: target.source });
        this.choose(target.start);
        break;
      case "words":
        this.#tagAt(target.tag, target.at);
        break;
      case "line":
        this.goToStart(target.start);
        if (item.kind === "voice") this.change(target.start + 1, { voice: item.key });
        else if (item.kind === "character") {
          this.say(target.start, this.studio.character(item.key)?.name ?? item.key, item.expression ?? null);
        }
        this.editor.focus();
    }
    this.write();
    this.look();
  }

  /** What writes a card at a place. The first one of a row keeps the empty line that is before it. */
  #cardAt(at: number, node: DocNode): RichStepJSON[] {
    const blocks = this.blocks();
    const index = blocks.findIndex((_, index) => startOf(blocks, index) === at);
    const [before, next] = [blocks[index - 1], blocks[index]];
    if (!next || !isChip(next) || next.attrs?.["gap"] !== true || (before && isChip(before))) return [replace(at, at, [node])];
    const first = { ...node, attrs: { ...node.attrs, gap: true } };
    return [{ stepType: "attr", pos: at, attr: "gap", value: false }, replace(at, at, [first])];
  }

  /** Whether words are selected that are read. */
  marking(): boolean {
    const { type, anchor, head } = this.editor.selection;
    return type === "text" && anchor !== head && this.#inWords(anchor!);
  }

  /** Has the selected words lead to the entry `key` of the glossary. */
  explain(key: string): void {
    const { anchor = 0, head = anchor } = this.editor.selection;
    const [from, to] = [Math.min(anchor, head), Math.max(anchor, head)];
    const tag = readTag(termTag(key, this.editor.textBetween(from, to, " ").trim()));
    if (tag === null) return;
    this.editor.dispatch({ steps: [replace(from, to, [tag])] });
    this.editor.run(setTextSelection(from + 1));
    this.editor.focus();
  }

  /** Writes a tag where the caret is. Whether it is in a line. */
  type(tag: string): boolean {
    const { type, head } = this.editor.selection;
    if (type !== "text" || !this.#inWords(head!)) return false;
    this.#tagAt(tag, head!);
    return true;
  }

  #tagAt(tag: string, at: number): void {
    this.editor.dispatch({ steps: [replace(at, at, [{ type: "tag", attrs: { source: tag } }])] });
    this.editor.run(setTextSelection(at + 1));
    this.editor.focus();
  }

  /** Whether a position is in words that are read. */
  #inWords(position: number): boolean {
    return ["narration_block", "line", "option_text"].includes((this.editor.resolve(position) as Resolved).parent);
  }

  #targetAt(item: Item, page: Point): Target {
    const node = card(sourceOf(this.studio, item));
    const row = this.#inRow(page);
    if (row !== null) {
      const there = row.card && written(this.editor.nodeAt(row.card.start) as DocNode);
      const source = there && inPlaceOf(there, item);
      if (row.card && there && source) {
        const says = item.kind === "mask" ? t("“%{words}” comes with it", { words: glance(this.studio, there).words }) : t("Instead of “%{words}”", { words: glance(this.studio, there).words });
        return { into: "card", start: row.card.start, source, says, aim: { ...row.card.frame, around: true } };
      }
      return { into: "between", at: row.at, node, says: this.#comesIn(item), aim: row.bar };
    }
    const blocks = this.blocks();
    const position = this.editor.posAtPageCoords({ ...page });
    const index = position === null ? blocks.length - 1 : blockAt(blocks, position);
    const block = blocks[index]!;
    const start = startOf(blocks, index);
    const there = this.editor.pageNodeRect(start) as Rect | null;
    const frame = this.editor.nodeRect(start) as Rect | null;
    if (there === null || frame === null) return { into: "between", at: startOf(blocks, blocks.length), node, aim: null };
    if (page.y >= there.y + BESIDE && page.y < there.y + there.height - BESIDE) {
      const said = block.type === "dialogue_block";
      if (item.kind === "variable" && position !== null && this.#inWords(position)) {
        const caret = this.editor.coordsAtPos(position) as Rect | null;
        const aim = caret && { ...caret, x: caret.x - 1, width: 2 };
        return { into: "words", at: position, tag: `{{${item.key}}}`, says: t("Its value, in these words"), aim };
      }
      if ((said || block.type === "narration_block") && item.kind === "character") {
        const face = item.expression === undefined ? t("Says this line") : t("Says it: %{expression}", { expression: spaced(item.expression) });
        return { into: "line", start, item, says: face, aim: { ...frame, around: true } };
      }
      if (said && item.kind === "voice") {
        return { into: "line", start, item, says: t("The voice of this line"), aim: { ...frame, around: true } };
      }
    }
    // Nothing stands before the first part of the scene.
    const first = Math.max(blocks.findIndex(({ type }) => type === "label_heading"), blocks[0]?.type === "scene_header" ? 0 : -1);
    const empty = block.type === "narration_block" && (block.content ?? []).length === 0;
    const before = index > first && (empty || page.y < there.y + there.height / 2);
    const under = before || index >= first ? index : first;
    const base = this.editor.nodeRect(startOf(blocks, under)) as Rect;
    return {
      into: "between",
      at: startOf(blocks, before ? under : under + 1),
      node,
      says: this.#comesIn(item),
      aim: { x: base.x, y: before ? base.y - 1 : base.y + base.height - 1, width: base.width, height: 2 },
    };
  }

  /** What something does between two lines, where its name does not say it. */
  #comesIn(item: Item): string | undefined {
    if (item.kind === "character") return t("Comes in here");
    return item.kind === "variable" ? t("Changes here") : undefined;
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
    if (at.parent === "narration_block" && /: $|[：﹕]$/.test(text)) this.#speak(at.start - 1, text);
    else if (text.endsWith("}")) this.#tag(head, text);
  }

  #speak(start: number, typed: string): void {
    const parts = /^\*{0,2}([^*:：﹕()（）/]+?)\*{0,2}(?:\s*[(（]([^)）]+)[)）]|\/(\S+))?\*{0,2}(?:: |[：﹕])$/.exec(typed);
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
    this.#suggest(lines);
    if (!/\n|^\s*(@\w|\*\*[^*]+\*\*.*:|## )/.test(lines)) return false;
    // Text before the first label is no script by itself.
    const { doc } = readScene(/^(---|## )/.test(lines) ? lines : `## pasted\n\n${lines}\n`);
    const skip = /^(---|## )/.test(lines) ? 0 : 1;
    // Nothing has the id of another line, wherever in the game that is.
    const known = new Set<Json | undefined>([...this.blocks().map((block) => block.attrs?.["id"]), ...this.studio.project.otherIds(this.buffer.file)]);
    const blocks = (doc.content ?? [])
      .slice(skip)
      .filter((block) => block.type !== "scene_header")
      .map((block) => {
        const id = block.attrs?.["id"];
        if (typeof id !== "string") return block;
        const taken = known.has(id);
        known.add(id);
        return taken ? { ...block, attrs: { ...block.attrs, id: null } } : block;
      });
    if (blocks.length === 0) return false;
    this.insert(blocks);
    return true;
  }

  /** Where a text that is pasted seems to say who speaks, tells once that this can be read as well. */
  #suggest(text: string): void {
    if (!text.includes("\n") || /^\s*(@\w|\*\*[^*]+\*\*.*:|## |---)/m.test(text) || !NAMED.test(text)) return;
    // Once it is there.
    requestAnimationFrame(() => {
      this.write();
      const there = this.buffer.text();
      once("paste", {
        title: t("Some of these lines seem to say who speaks"),
        detail: t("They were pasted as they are written. Studio can make them dialogue, and shows what comes of it first."),
        action: {
          label: t("Paste as dialogue…"),
          run: () => {
            this.write();
            if (this.buffer.text() === there) this.retrace(false);
            const put = (blocks: readonly DocNode[]) => (this.studio.put(blocks), true);
            this.studio.pasting.set(new Pasting(this.studio, text, { file: this.buffer.file, own: [], instead: false, put }));
          },
        },
      });
    });
  }
}

/** The node of an inline tag as it is written; `null` when it is none. */
export function readTag(source: string): DocNode | null {
  const { doc } = readScene(`## x\n\nx${source}x\n`);
  const inline = doc.content?.[1]?.content ?? [];
  return inline.length === 3 && inline[1]!.type === "tag" && doc.content![1]!.type === "narration_block" ? inline[1]! : null;
}
