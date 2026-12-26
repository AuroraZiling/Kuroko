import { StudioScript } from "kuroko/studio";

import { cardOf, ownDirectives } from "../native/script";
import type { Card, DirectiveInfo, Field, OwnCall, OwnDirective } from "../native/types";
import type { IconName } from "../ui";
import { t, w } from "../words";
import { askedOfParam, callNamed, heading } from "./asking";

/** Those that every game has. */
export const directives = StudioScript.directives() as unknown as DirectiveInfo[];

const ICONS: Record<string, IconName> = {
  bg: "image",
  cg: "image",
  show: "enter",
  move: "move",
  hide: "leave",
  prop: "flag",
  camera: "camera",
  animate: "move",
  fx: "effect",
  video: "film",
  bgm: "music",
  bgs: "music",
  se: "sound",
  voice: "sound",
  stop: "mute",
  mode: "book",
  hud: "panel",
  wait: "clock",
  set: "variable",
  local: "variable",
  random: "variable",
  choice: "choice",
  if: "branch",
  elif: "branch",
  else: "branch",
  endif: "branch",
  jump: "jump",
  call: "screen",
  ending: "flag",
  return: "previous",
};

/** Those that lead the story away: nothing runs after them. */
export const LEADS = ["jump", "return"];

/** What the open game calls so itself. */
const ownOf = (name: string): OwnDirective | undefined => ownDirectives().find((own) => own.name === name);

/**
 * What is chosen most of the time, in the directives that can say much more. The rest is in a fold; the others have
 * all of theirs in view.
 */
const COMMON: { [directive: string]: readonly string[] } = {
  bg: ["key", "description", "transition"],
  cg: ["key", "description", "transition"],
  show: ["character", "expression", "at", "enter"],
  move: ["character", "at", "duration"],
  prop: ["key", "description", "at", "size", "enter", "clear", "exit"],
  camera: ["zoom", "pan", "shake", "reset"],
  fx: ["effect", "on", "intensity", "clear"],
  bgm: ["key", "fade", "volume"],
  bgs: ["id", "key", "fade", "volume"],
  se: ["key", "volume", "loop", "fade"],
};

/** The fields of a directive, and those of its fold: one alone takes no less room there. */
export function sorted(card: Card): { common: Field[]; more: Field[] } {
  if (ownOf(card.name)) {
    const { fields } = ownOf(card.name)!;
    // Those that the game says something about come as it lists them.
    const place = ({ key }: Field) => (fields.some(([name]) => name === key) ? fields.findIndex(([name]) => name === key) : fields.length);
    const listed = card.fields.toSorted((a, b) => place(a) - place(b));
    const aside = (field: Field) => askedOfParam(card.name, field)?.advanced === true;
    return { common: listed.filter((field) => !aside(field)), more: listed.filter(aside) };
  }
  const common = COMMON[card.name];
  const more = common === undefined ? [] : card.fields.filter(({ key }) => !common.includes(key));
  return more.length < 2 ? { common: card.fields, more: [] } : { common: card.fields.filter((field) => !more.includes(field)), more };
}

export const directiveIcon = (name: string): IconName => ICONS[name] ?? (ownOf(name) ? "effect" : "comment");

/** The sign of a line of staging. A part of the story that is played and left again has that of the story map. */
export const sourceIcon = (source: string): IconName => (calledLabel(source) === null ? directiveIcon(directiveName(source)) : "restart");

/** The name after the `@`. */
export const directiveName = (source: string): string => /^@([a-z_]+)/.exec(source.trim())?.[1] ?? "";

const TITLES: Record<string, string> = {
  bg: w("Background"),
  cg: w("Event picture"),
  show: w("Show"),
  move: w("Move"),
  hide: w("Hide"),
  prop: w("Prop"),
  camera: w("Camera"),
  animate: w("Movement"),
  fx: w("Effect"),
  video: w("Video"),
  bgm: w("Music"),
  bgs: w("Ambience"),
  se: w("Sound"),
  voice: w("Voice"),
  stop: w("Stop"),
  mode: w("Text mode"),
  hud: w("Values on screen"),
  wait: w("Wait"),
  set: w("Set"),
  local: w("Keep for this call"),
  random: w("Roll a number"),
  choice: w("Choice"),
  if: w("If"),
  elif: w("Else if"),
  else: w("Else"),
  endif: w("End if"),
  jump: w("Jump"),
  call: w("Call"),
  ending: w("Ending"),
  return: w("Go back"),
};

export const directiveTitle = (name: string): string => name in TITLES ? t(TITLES[name]!) : ownOf(name) ? heading(name) : `@${name}`;

/** The game's own ones, as the menus offer them. */
export const ownInfos = (): DirectiveInfo[] =>
  ownDirectives().map(({ name, example, description, lines }) => ({ name, example, about: description || lines.join("  "), row: true }));

/** Those that run where only `allowed` may: also the game's own, as long as they are made of these. */
export const among = (allowed: readonly string[]): DirectiveInfo[] => {
  const fits = (name: string): boolean => ownOf(name)?.lines.every((line) => allowed.includes(directiveName(line))) === true;
  return [...directives.filter(({ name }) => allowed.includes(name)), ...ownInfos().filter(({ name }) => fits(name))];
};

const FIELDS: Record<string, string> = {
  key: w("File"),
  description: w("Shows"),
  transition: w("Transition"),
  wait: w("Wait for it"),
  unlock: w("In the gallery"),
  character: w("Character"),
  expression: w("Expression"),
  outfit: w("Outfit"),
  pose: w("Pose"),
  at: w("Place"),
  scale: w("Scale"),
  size: w("Size"),
  flip: w("Mirrored"),
  z: w("Layer"),
  enter: w("Comes in"),
  exit: w("Goes out"),
  duration: w("Takes"),
  ease: w("Pace"),
  zoom: w("Zoom"),
  pan: w("Pan"),
  shake: w("Shake"),
  reset: w("Back to normal"),
  effect: w("Effect"),
  on: w("On"),
  animation: w("Movement"),
  rotate: w("Turned, in degrees"),
  opacity: w("Opacity"),
  tint: w("Color over it"),
  blend: w("Mixes in as"),
  next: w("Then plays"),
  lowpass: w("Muffled above, in hertz"),
  intensity: w("Strength"),
  clear: w("Take it away"),
  skippable: w("Can be skipped"),
  loop: w("Repeats"),
  fade: w("Fades over"),
  volume: w("Volume"),
  loop_start: w("Loop from"),
  loop_end: w("Loop to"),
  id: w("Name"),
  rate: w("Speed"),
  char: w("Character"),
  target: w("What"),
  mode: w("Mode"),
  visible: w("Values on screen"),
  lock: w("Cannot be skipped"),
  var: w("Variable"),
  op: w("How"),
  value: w("Value"),
  low: w("From"),
  high: w("To"),
  label: w("Label"),
  args: w("Values"),
  bind: w("Result goes to"),
  title: w("Title"),
  condition: w("When"),
};

/** What a value is called: those of the game's own directives as they say it, or by the name they have there. */
export const fieldTitle = (field: Pick<Field, "key" | "kind" | "required">, directive = ""): string =>
  field.kind === "param" ? (askedOfParam(directive, field)?.title ?? heading(field.key)) : t(FIELDS[field.key] ?? field.key);

const ROW = new Set(directives.filter(({ row }) => row).map(({ name }) => name));

/** The label that a `@call` plays; `null` for one of the game's own screens, and for anything else. */
export const calledLabel = (source: string): string | null => /^@call\s+([a-z0-9_]*#[a-z0-9_]+)/.exec(source.trim())?.[1] ?? null;

/** What the game declares for the screen or the function that a `@call` leads to; `null` for anything else. */
export const callOf = (source: string): OwnCall | null => {
  const target = /^@call\s+(\w+:\w+)/.exec(source.trim())?.[1];
  return target === undefined ? null : callNamed(target);
};

/** Whether a directive stands in a row with its neighbors: what is seen and heard, and what is noted down. */
export const inRow = (source: string): boolean => {
  const name = directiveName(source);
  return calledLabel(source) === null && (ROW.has(name) || !(name in TITLES));
};

const cards = new Map<string, Card | string>();
/** The game's own directives that these were read with. */
let readWith: readonly OwnDirective[] | null = null;

/** The form of a directive, or what is wrong with it. */
export function readCard(source: string): Card | string {
  if (readWith !== ownDirectives()) {
    cards.clear();
    readWith = ownDirectives();
  }
  const known = cards.get(source);
  if (known !== undefined) return known;
  if (cards.size > 1000) cards.clear();
  let card: Card | string;
  try {
    card = cardOf(source);
  } catch (error) {
    card = error instanceof Error ? error.message : String(error);
  }
  cards.set(source, card);
  return card;
}

/** Everything a directive says, in the order it says it. */
export function wordsOf(source: string): string {
  const card = readCard(source);
  if (typeof card === "string") return source;
  // The arguments of a call are among its values already.
  const written = card.fields.filter((field) => field.value !== null && field.value !== "" && field.kind !== "arg");
  return [directiveTitle(card.name), ...written.map((field) => say(field, card.name))].join("  ·  ");
}

function say(field: Field, directive: string): string {
  const value = field.value!;
  const title = fieldTitle(field, directive);
  if (field.kind === "flag" || field.kind === "bool") {
    return value === "true" ? title.toLowerCase() : t("not %{field}", { field: title.toLowerCase() });
  }
  const plain =
    (field.required && field.kind !== "param") ||
    ["description", "expression", "title", "at", "transition", "enter", "exit"].includes(field.key);
  return plain ? value.replaceAll("_", " ") : `${title.toLowerCase()} ${value}`;
}
