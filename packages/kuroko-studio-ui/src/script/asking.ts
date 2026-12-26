// What a game asks for in its own words: the arguments of its screens, and the parameters of the directives it brings.
// How each is asked for is said in the game's files. What they do not say follows from the type.

import { ownCalls, ownDirectives } from "../native/script";
import type { AssetKind, Control, Field, FieldHint, FieldType, ItemSpec, Json, OwnArg, OwnCall, RecordField, Snapshot, VariableType } from "../native/types";
import type { Option } from "../ui";
import { typeOf } from "./conditions";
import { labelOptions, variableOptions } from "./variables";

/** A value that is asked for, with everything its control needs. */
export interface Asked {
  name: string;
  /** What it is called in the form. */
  title: string;
  help: string | null;
  /**
   * `list` is for a list without options: a text in each line. `record` is for one of a collection, and `items` for
   * several things of the game, in their order.
   */
  control: Control | "list" | "record" | "items";
  /** What it has to be; `null` where any text will do. */
  type: FieldType | null;
  /** For a picture or a sound: of which kind. */
  kind: AssetKind | null;
  /** For a record: of which collection. */
  collection: string | null;
  /** For a list of things of the game: how each of them is asked for. */
  item: Asked | null;
  options: { value: Json; title: string }[];
  min: number | null;
  max: number | null;
  step: number | null;
  required: boolean;
  /** What it is where it is left out, as the script would write it. */
  usual: string | null;
  advanced: boolean;
}

/** A name of the files as a title. */
export const heading = (name: string): string => {
  const words = name.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};

const PICTURES: readonly AssetKind[] = ["bg", "cg", "prop", "ui", "mask", "sprite", "face", "model", "video"];

/** The control for a type that nothing more is said about. */
function controlFor(type: FieldType | null, kind: AssetKind | null, { min, max, options }: FieldHint): Asked["control"] {
  if (type === "list") return options === undefined ? "list" : "multi-select";
  if (options !== undefined) return "select";
  switch (type) {
    case "bool":
      return "switch";
    case "int":
    case "float":
      return "number";
    case "asset":
      return kind === null || PICTURES.includes(kind) ? "image" : "audio";
    case "character":
    case "label":
      return type;
    case "ref":
      return "record";
    default:
      return min !== undefined || max !== undefined ? "number" : "text";
  }
}

/** The things of the game that a list can have, one below the other. */
const NAMED: readonly FieldType[] = ["asset", "character", "label", "ref"];

type Rest = Pick<Asked, "required" | "usual"> & { kind?: AssetKind; collection?: string; items?: ItemSpec };

function asked(name: string, type: FieldType | null, hint: FieldHint, rest: Rest): Asked {
  const kind = rest.kind ?? hint.kind ?? null;
  const { items } = rest;
  const item = items !== undefined && NAMED.includes(items.type) ? asked(name, items.type, {}, { ...items, required: true, usual: null }) : null;
  const control = item !== null && hint.options === undefined ? "items" : (hint.control ?? controlFor(type, kind, hint));
  const { min = null, max = null, step = null } = hint;
  return {
    name,
    title: hint.label ?? heading(name),
    help: hint.help ?? null,
    // A slider goes from somewhere to somewhere.
    control: control === "slider" && (min === null || max === null || min >= max) ? "number" : control,
    type,
    kind,
    collection: rest.collection ?? null,
    item,
    options: (hint.options ?? []).map(({ value, label }) => ({ value, title: label ?? String(value) })),
    min,
    max,
    step,
    required: rest.required,
    usual: rest.usual,
    advanced: hint.advanced ?? false,
  };
}

/** An argument of one of the game's screens. */
export const askedOfArg = ({ name, type, kind, collection, items, optional, editor }: OwnArg): Asked =>
  asked(name, type, editor ?? {}, { kind, collection, items, required: !optional, usual: null });

/** What a record says in one of its fields. */
export const askedOfField = ({ name, type, kind, collection, items, optional, multiline, editor }: RecordField): Asked =>
  asked(name, type, multiline ? { ...editor, control: "multiline" } : (editor ?? {}), { kind, collection, items, required: !optional, usual: null });

/** How a directive of the game's own asks for a parameter; `null` where it says nothing about that. */
export function askedOfParam(directive: string, field: Pick<Field, "key" | "required"> & { usual?: string | null }): Asked | null {
  const own = ownDirectives().find(({ name }) => name === directive);
  const hint = own?.fields.find(([name]) => name === field.key)?.[1];
  return hint === undefined ? null : asked(field.key, null, hint, { required: field.required, usual: field.usual ?? null });
}

/** What the game declares for a `@call`, by its target. */
export const callNamed = (target: string): OwnCall | null => ownCalls().find((call) => call.target === target) ?? null;

/** What writers know one of the game's screens by. */
export const callTitle = (target: string): string => callNamed(target)?.name ?? target;

/** The variables that hold what fits. */
export function fitting(snapshot: Snapshot, type: FieldType | null): Option[] {
  const all = variableOptions(snapshot);
  if (type === null) return all;
  const held: readonly VariableType[] = type === "float" ? ["float", "int"] : type === "asset" || type === "character" || type === "label" || type === "ref" ? ["string"] : [type];
  return all.filter(({ value }) => {
    const holds = typeOf(snapshot, value);
    return holds !== null && held.includes(holds);
  });
}

/** What a value begins with that has to be given: something of this game, or the least there is. */
export function startOf(snapshot: Snapshot, file: string | null, { control, type, kind, collection, options, min, max }: Asked): Json {
  const least = min !== null && min > 0 ? min : max !== null && max < 0 ? max : (min ?? 0);
  if (control === "slider" || control === "number") return least;
  if (options.length > 0) return type === "list" ? [] : options[0]!.value;
  if (control === "image" || control === "audio") {
    const { assets, unresolved } = snapshot;
    return [...assets, ...unresolved].find((asset) => asset.kind === kind)?.key ?? `new_${kind ?? "asset"}`;
  }
  if (control === "record") return snapshot.collections.find(({ name }) => name === collection)?.records[0]?.id ?? "";
  if (control === "color") return "#ffffff";
  if (control === "character" || type === "character") return snapshot.characters[0]?.id ?? "somebody";
  if (control === "label" || type === "label") return labelOptions(snapshot, file)[0]?.value ?? "#start";
  if (control === "switch" || type === "bool") return false;
  if (type === "list") return [];
  return type === "int" || type === "float" ? least : "";
}
