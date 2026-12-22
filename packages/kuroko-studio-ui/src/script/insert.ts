// What the menus of the visual editor write.

import { StudioScript } from "kuroko/studio";

import type { CharacterCard, DirectiveInfo, DocNode, Field } from "../native/types";
import type { Studio } from "../studio";
import type { IconName } from "../ui";
import { labelOptions, variableOptions } from "./CardForm";
import { directiveIcon, directives, directiveTitle, readCard } from "./directives";

export interface Insert {
  id: string;
  group: string;
  title: string;
  hint: string;
  icon?: IconName;
  /** A character's color. */
  swatch?: string;
  keywords: string;
  /** Opens the form of what was written. */
  form?: boolean;
  make: () => DocNode[];
}

/** A directive with something of this game in every place that needs a value. */
export function example(studio: Studio, directive: DirectiveInfo): string {
  const card = readCard(directive.example);
  if (typeof card === "string") return directive.example;
  const fill = (source: string, field: Field) => {
    const value = field.required ? likely(studio, field) : null;
    if (value === null) return source;
    try {
      return StudioScript.setField(source, field.key, value);
    } catch {
      return source;
    }
  };
  return card.fields.reduce(fill, directive.example);
}

function likely(studio: Studio, field: Field): string | null {
  const { assets, characters, unresolved, calls } = studio.snapshot();
  switch (field.kind) {
    case "asset": {
      const kind = field.asset;
      return [...assets, ...unresolved].find((asset) => asset.kind === kind)?.key ?? `new_${kind}`;
    }
    case "character":
      return field.value === "all" ? null : (characters[0]?.id ?? null);
    case "variable":
      return variableOptions(studio.snapshot())[0]?.value ?? null;
    case "label":
      return labelOptions(studio.snapshot(), studio.scene())[0]?.value ?? null;
    case "call":
      return calls[0] ?? "ui:Screen";
    case "name":
      return "new";
    default:
      return null;
  }
}

export function dialogue(character: CharacterCard): DocNode {
  return { type: "dialogue_block", content: [{ type: "speaker", attrs: { speaker: character.name } }, { type: "line" }] };
}

const card = (source: string): DocNode => ({
  type: source.startsWith("@call") ? "call_block" : "directive_card",
  attrs: { source },
});

const option = (): DocNode => ({ type: "choice_option", content: [{ type: "option_text" }, { type: "option_effect" }] });

/** Labels that are not taken. */
function freshLabel(studio: Studio): string {
  const taken = new Set(studio.sceneInfo()?.labels.map(({ id }) => id));
  let count = taken.size + 1;
  while (taken.has(`part_${count}`)) count += 1;
  return `part_${count}`;
}

/** Everything that can stand on a line of its own. */
export function inserts(studio: Studio): Insert[] {
  const lines = studio.snapshot().characters.map((character) => ({
    id: `line:${character.id}`,
    group: "Lines",
    title: character.name,
    hint: "says something",
    swatch: character.theme_color,
    keywords: [character.id, ...character.aliases, "dialogue say"].join(" "),
    make: () => [dialogue(character)],
  }));
  const story: Insert[] = [
    {
      id: "choice",
      group: "Story",
      title: "Choice",
      hint: "Let the player choose",
      icon: "choice",
      keywords: "menu option branch",
      make: () => [{ type: "choice_block", content: [option(), option()] }],
    },
    {
      id: "label",
      group: "Story",
      title: "Label",
      hint: "A part of the scene that can be jumped to",
      icon: "label",
      keywords: "heading section part",
      form: true,
      make: () => [{ type: "label_heading", attrs: { label: freshLabel(studio), title: "" } }],
    },
    {
      id: "if",
      group: "Story",
      title: "Condition",
      hint: "Lines for when something holds",
      icon: "branch",
      keywords: "if else elif",
      form: true,
      make: () => {
        const condition = variableOptions(studio.snapshot())[0]?.value ?? "true";
        return [card(`@if ${condition}`), { type: "narration_block" }, card("@endif")];
      },
    },
  ];
  const inside = studio.snapshot();
  const others = directives.filter(({ name }) => !["choice", "if", "endif"].includes(name));
  const group = (name: string) => {
    if (["jump", "set", "call", "ending", "return", "elif", "else"].includes(name)) return "Story";
    return ["bgm", "bgs", "se", "voice", "stop"].includes(name) ? "Sound" : "Staging";
  };
  const staged = others.map((directive) => ({
    id: directive.name,
    group: group(directive.name),
    title: directiveTitle(directive.name),
    hint: directive.about,
    icon: directiveIcon(directive.name),
    keywords: `${directive.name} ${directive.example}`,
    form: !["else", "return"].includes(directive.name) && !(directive.name === "call" && inside.calls.length === 0),
    make: () => [card(example(studio, directive))],
  }));
  const note: Insert = {
    id: "comment",
    group: "Notes",
    title: "Comment",
    hint: "A note that players never see",
    icon: "comment",
    keywords: "note todo remark",
    make: () => [{ type: "comment_block" }],
  };
  const all = [...lines, ...staged, ...story, note];
  const order = ["Lines", "Staging", "Sound", "Story", "Notes"];
  return order.flatMap((name) => all.filter((insert) => insert.group === name));
}

export interface InlineInsert {
  source: string;
  title: string;
  hint: string;
  icon: IconName;
}

/** What can stand in the middle of a line. */
export function inlineInserts(studio: Studio): InlineInsert[] {
  const variable = variableOptions(studio.snapshot())[0]?.value ?? "name";
  const sound = directives.find(({ name }) => name === "se")!;
  return [
    { source: "{w}", title: "Wait for a press", hint: "The line goes on when the player does", icon: "clock" },
    { source: "{w=0.5}", title: "Short pause", hint: "The line goes on after a moment", icon: "clock" },
    { source: "{nw}", title: "Go on by itself", hint: "At the end of a line that is cut off", icon: "next" },
    { source: `{do: ${example(studio, sound)}}`, title: "Something happens", hint: "A sound or a move in mid-line", icon: "effect" },
    { source: `{{${variable}}}`, title: "A variable", hint: "Its value is part of the line", icon: "variable" },
    { source: "{ruby:word|reading}", title: "Reading", hint: "Small text above a word", icon: "paragraph" },
  ];
}
