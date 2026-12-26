// What the menus of the visual editor write.

import { literal, setField } from "../native/script";
import type { AssetKind, CharacterCard, DirectiveInfo, DocNode, Field, OwnCall } from "../native/types";
import type { FileKind, Item } from "../library/items";
import type { Studio } from "../studio";
import type { IconName } from "../ui";
import { t, w } from "../words";
import { askedOfArg, askedOfParam, startOf } from "./asking";
import { firstTest, writeCondition } from "./conditions";
import { directiveIcon, directives, directiveTitle, ownInfos, readCard } from "./directives";
import { labelOptions, variableOptions } from "./variables";
import { card, emptyOption, termTag } from "./visual";

export interface Insert {
  id: string;
  group: string;
  title: string;
  hint: string;
  icon?: IconName;
  /** A character's color. */
  swatch?: string;
  /** What it is about, to be seen or heard before it is written. */
  item?: Item;
  keywords: string;
  make: () => DocNode[];
}

/** A directive with something of this game in every place that needs a value. */
export function example(studio: Studio, directive: DirectiveInfo): string {
  const card = readCard(directive.example);
  if (typeof card === "string") return directive.example;
  const fill = (source: string, field: Field) => {
    const value = field.required ? likely(studio, field, card.name) : null;
    if (value === null) return source;
    try {
      return setField(source, field.key, value);
    } catch {
      return source;
    }
  };
  return card.fields.reduce(fill, directive.example);
}

/** One of the game's own screens, with something in every place that needs a value. */
export function exampleCall(studio: Studio, { target, args }: OwnCall): string {
  const given = args.map(askedOfArg).filter(({ required }) => required);
  const values = given.map((asked) => `${asked.name}=${literal(startOf(studio.snapshot(), studio.scene(), asked))}`);
  return `@call ${target}(${values.join(", ")})`;
}

function likely(studio: Studio, field: Field, directive: string): string | null {
  const { animations, assets, characters, unresolved, calls } = studio.snapshot();
  switch (field.kind) {
    case "asset": {
      const kind = field.asset;
      return [...assets, ...unresolved].find((asset) => asset.kind === kind)?.key ?? `new_${kind}`;
    }
    case "character":
      return field.value === "all" ? null : (characters[0]?.id ?? null);
    case "subject":
      return characters[0]?.id ?? "camera";
    case "keyframes":
      return Object.keys(animations)[0] ?? null;
    case "variable":
      return variableOptions(studio.snapshot())[0]?.value ?? null;
    case "label":
      return labelOptions(studio.snapshot(), studio.scene())[0]?.value ?? null;
    case "call":
      return calls[0]?.target ?? "ui:Screen";
    case "param": {
      const asked = askedOfParam(directive, field);
      return asked && (String(startOf(studio.snapshot(), studio.scene(), asked)) || null);
    }
    case "name":
      return "new";
    default:
      return null;
  }
}

export function dialogue(character: CharacterCard): DocNode {
  return { type: "dialogue_block", content: [{ type: "speaker", attrs: { speaker: character.name } }, { type: "line" }] };
}


/** Labels that are not taken. */
function freshLabel(studio: Studio): string {
  const taken = new Set(studio.sceneInfo()?.labels.map(({ id }) => id));
  let count = taken.size + 1;
  while (taken.has(`part_${count}`)) count += 1;
  return `part_${count}`;
}

/** What the menus call the directives of the game's own. */
const OWN = w("This game's own");

/** Everything that can stand on a line of its own. */
export function inserts(studio: Studio): Insert[] {
  const lines = studio.snapshot().characters.map((character) => ({
    id: `line:${character.id}`,
    group: t("Lines||somebody says"),
    title: character.name,
    hint: t("says something"),
    swatch: character.theme_color,
    item: { kind: "character" as const, key: character.id },
    keywords: [character.id, ...character.aliases, "dialogue say"].join(" "),
    make: () => [dialogue(character)],
  }));
  const story: Insert[] = [
    {
      id: "choice",
      group: t("Story"),
      title: t("Choice"),
      hint: t("Let the player choose"),
      icon: "choice",
      keywords: "menu option branch",
      make: () => [{ type: "choice_block", content: [emptyOption(), emptyOption()] }],
    },
    {
      id: "label",
      group: t("Story"),
      title: t("Label"),
      hint: t("A part of the scene that can be jumped to"),
      icon: "label",
      keywords: "heading section part",
      make: () => [{ type: "label_heading", attrs: { label: freshLabel(studio), title: "" } }],
    },
    {
      id: "if",
      group: t("Story"),
      title: t("Condition"),
      hint: t("Lines for when something holds"),
      icon: "branch",
      keywords: "if else elif",
      make: () => {
        const test = firstTest(studio.snapshot());
        const condition = test === null ? "true" : writeCondition({ any: false, tests: [test] });
        return [card(`@if ${condition}`), { type: "narration_block" }, card("@endif")];
      },
    },
  ];
  const { calls } = studio.snapshot();
  const [first] = labelOptions(studio.snapshot(), studio.scene());
  // The game's screens are offered by their names: what is left of a call is one of a part of the story.
  const others = directives.filter(({ name }) => !["choice", "if", "endif"].includes(name) && !(name === "call" && calls.length > 0 && first === undefined));
  const group = (name: string) => {
    if (["jump", "set", "local", "random", "call", "ending", "return", "elif", "else"].includes(name)) return t("Story");
    return ["bgm", "bgs", "se", "voice", "stop"].includes(name) ? t("Sound") : t("Staging");
  };
  const own = ownInfos();
  const staged = [...others, ...own].map((directive) => ({
    id: directive.name,
    group: own.includes(directive) ? t(OWN) : group(directive.name),
    title: directiveTitle(directive.name),
    hint: t(directive.about),
    icon: directiveIcon(directive.name),
    keywords: `${directive.name} ${directive.example}`,
    make: () => [card(directive.name === "call" && calls.length > 0 ? `@call ${first!.value}` : example(studio, directive))],
  }));
  const screens = calls.map((call): Insert => ({
    id: `call:${call.target}`,
    group: t(OWN),
    title: call.name ?? call.target,
    hint: call.description ?? (call.kind === "ui" ? t("A screen of the game's own") : t("Something the game works out by itself")),
    icon: directiveIcon("call"),
    keywords: `call screen ${call.target} ${call.args.map(({ name, editor }) => `${name} ${editor?.label ?? ""}`).join(" ")}`,
    make: () => [card(exampleCall(studio, call))],
  }));
  const note: Insert = {
    id: "comment",
    group: t("Notes"),
    title: t("Comment"),
    hint: t("A note that players never see"),
    icon: "comment",
    keywords: "note todo remark",
    make: () => [{ type: "comment_block" }],
  };
  return [...lines, ...staged, ...screens, ...story, note];
}

/** What is meant first: what happens in the story, or who is in it and what the game has. */
export type Meant = "story" | "cast";

/** The groups of the menus, in the order they are likely to be meant. */
const ORDER: { [meant in Meant]: string[] } = {
  story: [w("Staging"), w("Story"), OWN, w("Sound"), w("Notes"), w("In the game"), w("Lines||somebody says")],
  cast: [w("Lines||somebody says"), w("In the game"), w("Staging"), w("Story"), OWN, w("Sound"), w("Notes")],
};
/** So many of what was written last come first. */
const LATELY = 4;
/** So many files are offered before anything is typed: the rest is found by name. */
const OFFERED = 24;

const spoken = (key: string) => key.replaceAll("_", " ");
const FOUND: { [kind in AssetKind]?: { directive: string; hint: string } } = {
  bg: { directive: "bg", hint: w("background") },
  cg: { directive: "cg", hint: w("event picture") },
  prop: { directive: "prop", hint: w("prop") },
  bgm: { directive: "bgm", hint: w("music") },
  bgs: { directive: "bgs", hint: w("ambience") },
  se: { directive: "se", hint: w("sound") },
  video: { directive: "video", hint: w("video") },
};

/** What the game has already, to be put in by its name: a background, a sound, a face, a part of the story. */
export function ready(studio: Studio): Insert[] {
  const snapshot = studio.snapshot();
  const group = t("In the game");
  const files = [...snapshot.assets, ...snapshot.unresolved].flatMap(({ kind, key }): Insert[] => {
    const found = kind === null ? undefined : FOUND[kind];
    const directive = directives.find(({ name }) => name === found?.directive);
    if (!found || !directive) return [];
    const make = () => [card(setField(example(studio, directive), "key", key))];
    const icon = directiveIcon(directive.name);
    return [{ id: `${kind}:${key}`, group, title: spoken(key), hint: t(found.hint), icon, item: { kind: kind as FileKind, key }, keywords: `${found.hint} ${key}`, make }];
  });
  const faces = snapshot.characters.flatMap(({ id, name, theme_color, expressions }) =>
    Object.keys(expressions).map((expression): Insert => ({
      id: `face:${id}/${expression}`,
      group,
      title: `${name} ${spoken(expression)}`,
      hint: t("comes in"),
      swatch: theme_color,
      item: { kind: "character", key: id, expression },
      keywords: `show ${id} ${expression}`,
      make: () => [card(`@show ${id}/${expression}`)],
    })),
  );
  const labels = labelOptions(snapshot, studio.scene()).map(({ value, title }): Insert => ({
    id: `label:${value}`,
    group,
    title,
    hint: t("goes on there"),
    icon: "jump",
    keywords: `jump ${value}`,
    make: () => [card(`@jump ${value}`)],
  }));
  return [...files, ...faces, ...labels];
}

/** The inserts that fit what is typed: those that begin with it first, and of these what is likely to be meant. */
export function matching(studio: Studio, typed: string, meant: Meant): Insert[] {
  const words = typed.toLowerCase().trim();
  const lately = studio.library.habits().written;
  const order = ORDER[meant].map((group) => t(group));
  if (words === "") {
    const all = [...inserts(studio), ...(meant === "cast" ? ready(studio).slice(0, OFFERED) : [])];
    const listed = order.flatMap((name) => all.filter((insert) => insert.group === name));
    // What was written last is likely to be written again. It keeps its place among the others too.
    const known = meant === "story" && lately.length > 0 ? [...listed, ...ready(studio)] : listed;
    const again = lately.slice(0, LATELY).flatMap((id) => known.find((insert) => insert.id === id) ?? []);
    return [...(meant === "story" ? again.map((insert) => ({ ...insert, id: `lately ${insert.id}`, group: t("Used lately") })) : []), ...listed];
  }
  const parts = words.split(/\s+/);
  const all = [...inserts(studio), ...ready(studio)].map((insert) => ({
    insert,
    title: insert.title.toLowerCase(),
    words: `${insert.title} ${insert.keywords}`.toLowerCase(),
  }));
  const rank = ({ title, words: known }: (typeof all)[number]) => {
    if (title.startsWith(words)) return 0;
    if (parts.every((part) => ` ${known}`.includes(` ${part}`))) return 1;
    return parts.every((part) => known.includes(part)) ? 2 : 3;
  };
  const ranked = all.map((entry) => ({ ...entry, rank: rank(entry) })).filter(({ rank }) => rank < 3);
  const likely = (insert: Insert) => order.indexOf(insert.group);
  const before = ({ id }: Insert) => (lately.includes(id) ? lately.indexOf(id) : lately.length);
  return ranked.toSorted((a, b) => a.rank - b.rank || before(a.insert) - before(b.insert) || likely(a.insert) - likely(b.insert)).map(({ insert }) => insert).slice(0, 40);
}

/** Remembers that something of the menus was written. */
export function wrote(studio: Studio, { id, item }: Insert): void {
  studio.library.wrote(id.replace(/^lately /, ""), item);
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
  const terms = studio.snapshot().glossary.map(({ key, title }): InlineInsert => ({
    source: termTag(key, title),
    title,
    hint: t("In the glossary"),
    icon: "book",
  }));
  return [
    { source: "{w}", title: t("Wait for a press"), hint: t("The line goes on when the player does"), icon: "clock" },
    { source: "{w=0.5}", title: t("Short pause"), hint: t("The line goes on after a moment"), icon: "clock" },
    { source: "{nw}", title: t("Go on by itself"), hint: t("At the end of a line that is cut off"), icon: "next" },
    { source: `{do: ${example(studio, sound)}}`, title: t("Something happens"), hint: t("A sound or a move in mid-line"), icon: "effect" },
    { source: `{{${variable}}}`, title: t("A variable"), hint: t("Its value is part of the line"), icon: "variable" },
    { source: "{ruby:word|reading}", title: t("Reading"), hint: t("Small text above a word"), icon: "paragraph" },
    ...terms,
  ];
}
