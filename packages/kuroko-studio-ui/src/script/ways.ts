// What the story does with the answer of a call: the `@if`, `@elif` and `@else` after it, one row for each. They are read
// from the script and written back into it, and nothing but what is changed is touched.

import { literal } from "../native/script";
import type { Collection, DocNode, Json, OwnCall } from "../native/types";
import type { Studio } from "../studio";
import { say } from "../ui";
import { t } from "../words";
import { numberOf, readCondition, unquoted, writeCondition } from "./conditions";
import { directiveName, readCard } from "./directives";
import { branchesOf, labelFor, type Passage, placedOf, rewrite } from "./passage";

/** One way the story goes on. */
export interface Way {
  /** Which of the branches it is. */
  at: number;
  /** The answer it is for; `undefined` where more than that is asked, and for what is left. */
  value: Json | undefined;
  /** What it asks for, as the script says it; `null` for `@else`. */
  condition: string | null;
  /** Where it jumps in the end. */
  to: string | null;
  /** How many other lines it has. */
  lines: number;
  /** Its own line in the file. */
  line: number;
}

export interface Ways {
  ways: Way[];
  /** What happens with any other answer; `null` where nothing is said about that. */
  otherwise: Way | null;
}

/** The place of a new part, where a way is to lead. */
export const NEW_PART = "+";

const sourceOf = (block: DocNode | undefined) => String(block?.attrs?.["source"] ?? "");
const nameOf = (block: DocNode | undefined) => (block?.type === "directive_card" || block?.type === "call_block" ? directiveName(sourceOf(block)) : "");

/** A literal of the script as a value; `undefined` for anything else. */
function valueOf(source: string): Json | undefined {
  if (source === "true" || source === "false") return source === "true";
  return numberOf(source) ?? unquoted(source) ?? undefined;
}

/** The answer that a condition is for, where it asks for nothing else. */
function answerOf(condition: string, variable: string): Json | undefined {
  const read = readCondition(condition);
  const [test, ...others] = read?.tests ?? [];
  return test === undefined || others.length > 0 || test.variable !== variable || test.op !== "==" ? undefined : valueOf(test.value);
}

const conditionOf = (block: DocNode | undefined) => sourceOf(block).replace(/^@(?:if|elif)\s*/, "");

/** The variable that keeps the answer of the call `at` these blocks. */
function keptIn(blocks: readonly DocNode[], at: number): string | null {
  const card = readCard(sourceOf(blocks[at]));
  return typeof card === "string" ? null : (card.fields.find(({ key }) => key === "bind")?.value ?? null);
}

/** After these the story is somewhere else. */
const LEAVES = ["jump", "return", "ending", "elif", "else", "endif"];

/** The first `@if` after a call that asks for its answer, before the story goes elsewhere or the answer is another one. */
function firstOf(blocks: readonly DocNode[], call: number, variable: string): number | null | "unread" {
  for (let at = call + 1; at < blocks.length; at += 1) {
    const block = blocks[at];
    const name = nameOf(block);
    // Something in it is wrong: what it asks for cannot be told.
    if (block?.type === "raw_block") return "unread";
    if (block?.type === "label_heading" || LEAVES.includes(name)) return null;
    if (name === "call" && keptIn(blocks, at) === variable) return null;
    if ((name === "set" || name === "random") && sourceOf(block).split(/\s+/)[1] === variable) return null;
    if (name !== "if") continue;
    const heads = [at, ...branchesOf(blocks, at)];
    const asks = (index: number) => readCondition(conditionOf(blocks[index]))?.tests.some((test) => test.variable === variable) ?? conditionOf(blocks[index]).includes(variable);
    if (heads.some((index) => ["if", "elif"].includes(nameOf(blocks[index])) && asks(index))) return at;
    at = heads.at(-1)!;
  }
  return null;
}

/** The jump that ends the lines between two heads; `-1` without one. */
function jumpIn(blocks: readonly DocNode[], from: number, to: number): number {
  return to - 1 > from && nameOf(blocks[to - 1]) === "jump" ? to - 1 : -1;
}

/** What the story does with the answer of the call at the caret; `null` where it goes nowhere, or that cannot be told. */
export function waysOf(studio: Studio, at: Passage): Ways | null {
  const text = studio.buffer(at.file)?.text();
  if (text === undefined) return null;
  const { doc, ranges } = placedOf(text);
  const blocks = doc.content ?? [];
  const variable = keptIn(blocks, at.index);
  if (variable === null) return null;
  const first = firstOf(blocks, at.index, variable);
  if (first === "unread") return null;
  if (first === null) return { ways: [], otherwise: null };
  const heads = [first, ...branchesOf(blocks, first)];
  const ways = heads.slice(0, -1).map((head, index): Way => {
    const next = heads[index + 1]!;
    const jump = jumpIn(blocks, head, next);
    const condition = nameOf(blocks[head]) === "else" ? null : conditionOf(blocks[head]);
    return {
      at: index,
      value: condition === null ? undefined : answerOf(condition, variable),
      condition,
      to: jump === -1 ? null : sourceOf(blocks[jump]).replace(/^@jump\s*/, ""),
      lines: next - head - 1 - (jump === -1 ? 0 : 1),
      line: ranges[head]?.start.line ?? 0,
    };
  });
  return { ways: ways.filter(({ condition }) => condition !== null), otherwise: ways.find(({ condition }) => condition === null) ?? null };
}

const card = (source: string): DocNode => ({ type: "directive_card", attrs: { source } });
const asking = (variable: string, value: Json) => writeCondition({ any: false, tests: [{ variable, op: "==", value: literal(value) }] });

/** Where a way leads: `null` goes on below, and a new part is named after `title`. */
export interface Destination {
  to: string | null;
  title?: string;
}

/**
 * Changes the blocks after the call at the caret, as long as that is still the call it was. `heads` are the lines of its
 * condition, the `@endif` the last of them, or none.
 */
function change(studio: Studio, at: Passage, write: (blocks: DocNode[], heads: number[], variable: string) => void): boolean {
  let done = false;
  rewrite(studio, at.file, (blocks) => {
    const variable = keptIn(blocks, at.index);
    if (sourceOf(blocks[at.index]) !== sourceOf(at.block) || variable === null) return blocks;
    const first = firstOf(blocks, at.index, variable);
    if (first === "unread") return blocks;
    write(blocks, first === null ? [] : [first, ...branchesOf(blocks, first)], variable);
    done = true;
    return blocks;
  });
  if (!done) say({ kind: "problem", title: t("Nothing was written"), detail: t("The card that was at the caret is not there anymore.") });
  return done;
}

/** The jump for a destination. A new part goes to the end of the scene. */
function jumpTo(blocks: DocNode[], { to, title = "" }: Destination): DocNode[] {
  if (to === null) return [];
  if (to !== NEW_PART) return [card(`@jump ${to}`)];
  const label = labelFor(title, blocks);
  blocks.push({ type: "label_heading", attrs: { label, title: title.trim() } });
  return [card(`@jump #${label}`)];
}

/** Has another answer go its own way, after those that do. The first one says as well where any other leads. */
export function addWay(studio: Studio, at: Passage, value: Json, destination: Destination): boolean {
  return change(studio, at, (blocks, heads, variable) => {
    const jump = jumpTo(blocks, destination);
    const condition = asking(variable, value);
    if (heads.length === 0) return void blocks.splice(at.index + 1, 0, card(`@if ${condition}`), ...jump, card("@else"), card("@endif"));
    const otherwise = heads.find((head) => nameOf(blocks[head]) === "else");
    blocks.splice(otherwise ?? heads.at(-1)!, 0, card(`@elif ${condition}`), ...jump);
  });
}

/** Has a way be for another answer. */
export function setAnswer(studio: Studio, at: Passage, way: Way, value: Json): boolean {
  return change(studio, at, (blocks, heads, variable) => {
    const head = heads[way.at]!;
    blocks[head] = { ...blocks[head]!, attrs: { ...blocks[head]!.attrs, source: `@${nameOf(blocks[head])} ${asking(variable, value)}` } };
  });
}

/** Has a way lead somewhere else; `null` is what happens with any other answer. Its other lines stay. */
export function leadTo(studio: Studio, at: Passage, way: Way | null, destination: Destination): boolean {
  return change(studio, at, (blocks, heads) => {
    const jump = jumpTo(blocks, destination);
    if (way === null) return void blocks.splice(heads.at(-1)!, 0, card("@else"), ...jump);
    const [head, next] = [heads[way.at]!, heads[way.at + 1]!];
    const old = jumpIn(blocks, head, next);
    if (old === -1) blocks.splice(next, 0, ...jump);
    else blocks.splice(old, 1, ...jump);
  });
}

/** Takes a way out, with the lines in it: its answer goes where any other does. */
export function removeWay(studio: Studio, at: Passage, way: Way): boolean {
  return change(studio, at, (blocks, heads) => {
    const [head, next] = [heads[way.at]!, heads[way.at + 1]!];
    const after = nameOf(blocks[next]);
    if (way.at > 0 || after === "endif") return void blocks.splice(head, next - head + (way.at === 0 ? 1 : 0));
    if (after === "elif") {
      blocks[next] = { ...blocks[next]!, attrs: { ...blocks[next]!.attrs, gap: blocks[head]!.attrs?.["gap"] ?? false, source: sourceOf(blocks[next]).replace("@elif", "@if") } };
    } else {
      // What was for every other answer is for all of them now.
      blocks.splice(heads.at(-1)!, 1);
      blocks.splice(next, 1);
    }
    blocks.splice(head, next - head);
  });
}

// The answers themselves

export const sameValue = (one: Json, other: Json) => JSON.stringify(one) === JSON.stringify(other);

/** An answer as writers know it: by the name it was given, or that of the record it is. */
export function answerTitle(call: OwnCall, value: Json, collections: readonly Collection[]): string {
  const name = call.results.find((result) => sameValue(result.value, value))?.name ?? recordsOf(call, collections).find((record) => record.value === value)?.title;
  if (name) return name;
  if (typeof value === "boolean") return value ? t("Yes") : t("No");
  return value === "" ? t("nothing||no value") : typeof value === "string" ? value : JSON.stringify(value);
}

/** The records that a call can answer with: those of the collections that its screen reads. */
export function recordsOf(call: OwnCall, collections: readonly Collection[]): { value: string; title: string }[] {
  if (call.returns !== "string") return [];
  const read = collections.filter(({ name }) => call.reads.includes(name));
  return read.flatMap(({ records }) => records.map(({ id, title }) => ({ value: id, title })));
}
