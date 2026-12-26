// A text that is to become lines of the script: what it is understood as, what the writer says to that, and the blocks
// that come of both. Nothing is written before the writer says so.

import { type Accessor, Clipboard, computed, type Signal, signal } from "nsh";

import { freshColor } from "../look/colors";
import type { DocNode, Manuscript, Paragraph, WrittenName } from "../native/types";
import type { Studio } from "../studio";
import { complain, say } from "../ui";
import { t } from "../words";

/** What the paragraphs become. */
export type Becomes = "dialogue" | "narration" | "choice";

/** Who a name is: somebody new, nobody, whose name stays among the words, or `id:` and who. */
export type Who = "new" | "words" | `id:${string}`;

/** Where the blocks go. */
export interface Goal {
  file: string;
  /** The ids of the lines they take the place of. */
  own: readonly string[];
  /** They take the place of lines that are there, and do not come in between them. */
  instead: boolean;
  /** Writes them, as one change. Whether it could. */
  put: (blocks: readonly DocNode[]) => boolean;
}

/** A row of what comes of it. */
export interface Shown {
  block: DocNode;
  /** Who says it. */
  name: string | null;
  color: string | null;
  words: string;
  /** Somebody may be speaking here, and nobody has said so. */
  unsure: boolean;
}

const known = (who: string): Who => `id:${who}`;
const inline = (nodes: readonly DocNode[]): object => (nodes.length > 0 ? { content: [...nodes] } : {});

/** What a block says, in its own words. */
export function gist(node: DocNode): string {
  if (node.type === "text") return node.text ?? "";
  if (node.type === "hard_break") return " ";
  if (node.type === "tag" || node.type === "directive_card" || node.type === "call_block") return String(node.attrs?.["source"] ?? "");
  if (node.type === "label_heading") return String(node.attrs?.["title"] || node.attrs?.["label"]);
  if (node.type === "raw_block" && node.content === undefined) return String(node.attrs?.["text"] ?? node.attrs?.["source"] ?? "");
  return (node.content ?? []).map(gist).filter(Boolean).join(node.type === "choice_block" ? " / " : "");
}

export class Pasting {
  readonly #studio: Studio;
  readonly goal: Goal;
  readonly text: string;
  readonly becomes: Signal<Becomes>;
  /** Every line is a paragraph; `null` leaves that to how the text looks. */
  readonly each: Signal<boolean | null> = signal<boolean | null>(null);
  /** What the writer said about the names. */
  readonly #said = signal<{ readonly [written: string]: Who }>({});
  /** Who says the paragraphs that have no name. */
  readonly rest: Signal<Who> = signal<Who>("words");
  readonly read: Accessor<Manuscript>;
  readonly shown: Accessor<Shown[]>;

  constructor(studio: Studio, text: string, goal: Goal, becomes: Becomes = "dialogue") {
    this.#studio = studio;
    this.text = text;
    this.goal = goal;
    this.becomes = signal<Becomes>(becomes);
    this.read = computed(() => studio.ask<Manuscript>((project) => project.manuscript(goal.file, text, this.each(), [...goal.own])));
    this.shown = computed(() => this.#shown());
  }

  whoOf(name: WrittenName): Who {
    const said = this.#said()[name.written];
    if (said !== undefined) return said;
    if (name.who.length === 1) return known(name.who[0]!);
    return name.who.length === 0 && name.likely ? "new" : "words";
  }

  /** Whether the writer has to look at a name: it is not clear whose it is, or that it is one. */
  unsure(name: WrittenName): boolean {
    return this.#said()[name.written] === undefined && name.who.length !== 1 && !(name.who.length === 0 && name.likely);
  }

  choose(name: WrittenName, who: Who): void {
    this.#said.update((said) => ({ ...said, [name.written]: who }));
  }

  /** Whether some paragraphs have no name. */
  unnamed(): boolean {
    return this.read().pieces.some(({ part }) => part !== undefined && part.said === null);
  }

  /** The names of those who come into the game with it. */
  newcomers(): string[] {
    if (this.becomes() !== "dialogue") return [];
    return this.read().names.filter((name) => this.whoOf(name) === "new").map(({ written }) => written);
  }

  /** What is left of a paragraph that nobody says: of a line of the script its words, and of any other text all of it. */
  #words({ plain, said }: Paragraph): readonly DocNode[] {
    return said !== null && this.goal.instead ? said.words : plain;
  }

  #blockOf(part: Paragraph): DocNode {
    const { id, plain, said } = part;
    const prose: DocNode = { type: "narration_block", attrs: { id }, ...inline(plain) };
    if (this.becomes() === "narration") return { type: "narration_block", attrs: { id }, ...inline(this.#words(part)) };
    const name = said === null ? null : this.read().names[said.name]!;
    const who = name === null ? this.rest() : this.whoOf(name);
    if (who === "words") return prose;
    const card = who === "new" ? undefined : this.#studio.character(who.slice("id:".length));
    if (who !== "new" && card === undefined) return prose;
    const { words, expression } = said === null ? { words: plain, expression: null } : this.#noted(part, Object.keys(card?.expressions ?? {}));
    const attrs = { ...said?.attrs, speaker: card?.name ?? name!.written, ...(expression === null ? {} : { expression }) };
    return { type: "dialogue_block", attrs: { id }, content: [{ type: "speaker", attrs }, { type: "line", ...inline(words) }] };
  }

  /** What is in brackets after a name is how they look, if they can look like that. Else it stays among the words. */
  #noted({ said, text }: Paragraph, expressions: readonly string[]): { words: readonly DocNode[]; expression: string | null } {
    const { note, words } = said!;
    if (note === null) return { words, expression: null };
    const plain = (name: string) => name.trim().toLowerCase().replaceAll(/[\s_-]+/g, "_");
    const expression = expressions.find((name) => plain(name) === plain(note));
    if (expression !== undefined) return { words, expression };
    const at = text.indexOf(note);
    const bracketed = text.slice(Math.max(0, at - 1), at + note.length + 1);
    return { words: [{ type: "text", text: `${bracketed} ` }, ...words], expression: null };
  }

  /** What is written. */
  blocks(): DocNode[] {
    return this.shown().map(({ block }) => block);
  }

  #shown(): Shown[] {
    const { pieces, names } = this.read();
    const cast = this.#studio.snapshot().characters;
    const fresh = this.newcomers();
    const row = (block: DocNode, unsure = false): Shown => {
      const speaker = block.type === "dialogue_block" ? String(block.content![0]!.attrs?.["speaker"] ?? "") : null;
      const card = cast.find(({ id, name, aliases }) => speaker !== null && [id, name, ...aliases].includes(speaker));
      const color = card?.theme_color ?? (speaker !== null && fresh.includes(speaker) ? freshColor(cast.length + fresh.indexOf(speaker)) : null);
      return { block, name: speaker, color, words: gist(speaker === null ? block : block.content![1]!), unsure };
    };
    if (this.becomes() !== "choice") {
      return pieces.map(({ node, part }) => (part === undefined ? row(node) : row(this.#blockOf(part), this.becomes() === "dialogue" && part.said !== null && this.unsure(names[part.said.name]!))));
    }
    // Paragraphs that follow each other are options of one choice.
    const blocks: DocNode[] = [];
    for (const { node, part } of pieces) {
      if (part === undefined) {
        blocks.push(node);
        continue;
      }
      const option: DocNode = { type: "choice_option", content: [{ type: "option_text", ...inline(this.#words(part)) }, { type: "option_effect" }] };
      const last = blocks.at(-1);
      if (last?.type === "choice_block" && last !== pieces.find(({ node }) => node === last)?.node) last.content!.push(option);
      else blocks.push({ type: "choice_block", content: [option] });
    }
    return blocks.map((block) => row(block));
  }

  /** Writes it, with everybody who is new. */
  confirm(): void {
    const studio = this.#studio;
    const { length } = studio.snapshot().characters;
    const people = this.newcomers().map((name, index) => ({ name, color: freshColor(length + index) }));
    const blocks = this.blocks();
    studio.pasting.set(null);
    if (blocks.length === 0) return;
    if (people.length === 0) return void this.goal.put(blocks);
    studio.together(t("The characters were not made"), (project) => project.addCast(people), () => this.goal.put(blocks));
  }
}

/** Shows what the text of the clipboard would be as lines of the scene that is open. */
export async function pasteAsDialogue(studio: Studio): Promise<void> {
  const file = studio.scene();
  if (file === null) return;
  try {
    const text = (await Clipboard.readText()) ?? "";
    if (text.trim() === "") return void say({ title: t("There is no text on the clipboard"), detail: t("Copy the dialogue where it is written, and come back.") });
    studio.pasting.set(
      new Pasting(studio, text, {
        file,
        own: [],
        instead: false,
        put: (blocks) => {
          studio.put(blocks);
          return true;
        },
      }),
    );
  } catch (error) {
    complain(t("The clipboard could not be read"), error);
  }
}
