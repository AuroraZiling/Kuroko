import { StudioScript } from "kuroko/studio";

import { cardOf, ownDirectives } from "../native/script";
import type { Card, DirectiveInfo, Field, OwnDirective } from "../native/types";
import type { IconName } from "../ui";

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

export const directiveIcon = (name: string): IconName => ICONS[name] ?? (ownOf(name) ? "effect" : "comment");

/** The sign of a line of staging. A part of the story that is played and left again has that of the story map. */
export const sourceIcon = (source: string): IconName => (calledLabel(source) === null ? directiveIcon(directiveName(source)) : "restart");

/** The name after the `@`. */
export const directiveName = (source: string): string => /^@([a-z_]+)/.exec(source.trim())?.[1] ?? "";

const TITLES: Record<string, string> = {
  bg: "Background",
  cg: "Event picture",
  show: "Show",
  move: "Move",
  hide: "Hide",
  prop: "Prop",
  camera: "Camera",
  animate: "Movement",
  fx: "Effect",
  video: "Video",
  bgm: "Music",
  bgs: "Ambience",
  se: "Sound",
  voice: "Voice",
  stop: "Stop",
  mode: "Text mode",
  hud: "HUD",
  wait: "Wait",
  set: "Set",
  local: "Keep for this call",
  random: "Roll a number",
  choice: "Choice",
  if: "If",
  elif: "Else if",
  else: "Else",
  endif: "End if",
  jump: "Jump",
  call: "Call",
  ending: "Ending",
  return: "Go back",
};

const heading = (name: string): string => {
  const words = name.replaceAll("_", " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
};

export const directiveTitle = (name: string): string => TITLES[name] ?? (ownOf(name) ? heading(name) : `@${name}`);

/** The game's own ones, as the menus offer them. */
export const ownInfos = (): DirectiveInfo[] =>
  ownDirectives().map(({ name, example, description, lines }) => ({ name, example, about: description || lines.join("  "), row: true }));

/** Those that run where only `allowed` may: also the game's own, as long as they are made of these. */
export const among = (allowed: readonly string[]): DirectiveInfo[] => {
  const fits = (name: string): boolean => ownOf(name)?.lines.every((line) => allowed.includes(directiveName(line))) === true;
  return [...directives.filter(({ name }) => allowed.includes(name)), ...ownInfos().filter(({ name }) => fits(name))];
};

const FIELDS: Record<string, string> = {
  key: "File",
  description: "Shows",
  transition: "Transition",
  wait: "Wait for it",
  unlock: "In the gallery",
  character: "Character",
  expression: "Expression",
  outfit: "Outfit",
  pose: "Pose",
  at: "Place",
  scale: "Scale",
  size: "Size",
  flip: "Mirrored",
  z: "Layer",
  enter: "Comes in",
  exit: "Goes out",
  duration: "Takes",
  ease: "Pace",
  zoom: "Zoom",
  pan: "Pan",
  shake: "Shake",
  reset: "Back to normal",
  effect: "Effect",
  on: "On",
  animation: "Movement",
  rotate: "Turned, in degrees",
  opacity: "Opacity",
  tint: "Color over it",
  blend: "Mixes in as",
  next: "Then plays",
  lowpass: "Muffled above, in hertz",
  intensity: "Strength",
  clear: "Take it away",
  skippable: "Can be skipped",
  loop: "Repeats",
  fade: "Fades over",
  volume: "Volume",
  loop_start: "Loop from",
  loop_end: "Loop to",
  id: "Name",
  rate: "Speed",
  char: "Character",
  target: "What",
  mode: "Mode",
  visible: "HUD",
  lock: "Cannot be skipped",
  var: "Variable",
  op: "How",
  value: "Value",
  low: "From",
  high: "To",
  label: "Label",
  args: "Values",
  bind: "Result goes to",
  title: "Title",
  condition: "When",
};

/** What a value is called: those of the game's own directives by the name they have there. */
export const fieldTitle = (field: Pick<Field, "key" | "kind">): string =>
  field.kind === "param" ? heading(field.key) : (FIELDS[field.key] ?? field.key);

const ROW = new Set(directives.filter(({ row }) => row).map(({ name }) => name));

/** The label that a `@call` plays; `null` for one of the game's own screens, and for anything else. */
export const calledLabel = (source: string): string | null => /^@call\s+([a-z0-9_]*#[a-z0-9_]+)/.exec(source.trim())?.[1] ?? null;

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
  const written = card.fields.filter((field) => field.value !== null && field.value !== "");
  return [directiveTitle(card.name), ...written.map(say)].join("  ·  ");
}

function say(field: Field): string {
  const value = field.value!;
  if (field.kind === "flag" || field.kind === "bool") {
    return value === "true" ? fieldTitle(field).toLowerCase() : `not ${fieldTitle(field).toLowerCase()}`;
  }
  const plain =
    (field.required && field.kind !== "param") ||
    ["description", "expression", "title", "at", "transition", "enter", "exit"].includes(field.key);
  return plain ? value.replaceAll("_", " ") : `${fieldTitle(field).toLowerCase()} ${value}`;
}
