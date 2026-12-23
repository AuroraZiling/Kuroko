import { StudioScript } from "kuroko/studio";

import type { Card, DirectiveInfo, Field } from "../native/types";
import type { IconName } from "../ui";

export const directives = StudioScript.directives() as unknown as DirectiveInfo[];

const ICONS: Record<string, IconName> = {
  bg: "image",
  cg: "image",
  show: "enter",
  move: "move",
  hide: "leave",
  prop: "flag",
  camera: "camera",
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
  choice: "choice",
  if: "branch",
  elif: "branch",
  else: "branch",
  endif: "branch",
  jump: "jump",
  call: "screen",
  ending: "flag",
  return: "home",
};

export const directiveIcon = (name: string): IconName => ICONS[name] ?? "comment";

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
  choice: "Choice",
  if: "If",
  elif: "Else if",
  else: "Else",
  endif: "End if",
  jump: "Jump",
  call: "Call",
  ending: "Ending",
  return: "Title screen",
};

export const directiveTitle = (name: string): string => TITLES[name] ?? `@${name}`;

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
  label: "Label",
  args: "Values",
  bind: "Result goes to",
  title: "Title",
  condition: "When",
};

export const fieldTitle = (key: string): string => FIELDS[key] ?? key;

const ROW = new Set(directives.filter(({ row }) => row).map(({ name }) => name));

/** Whether a directive stands in a row with its neighbors: what is seen and heard, and what is noted down. */
export const inRow = (source: string): boolean => {
  const name = directiveName(source);
  return ROW.has(name) || !(name in TITLES);
};

const cards = new Map<string, Card | string>();

/** The form of a directive, or what is wrong with it. */
export function readCard(source: string): Card | string {
  const known = cards.get(source);
  if (known !== undefined) return known;
  if (cards.size > 1000) cards.clear();
  let card: Card | string;
  try {
    card = StudioScript.card(source) as unknown as Card;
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
    return value === "true" ? fieldTitle(field.key).toLowerCase() : `not ${fieldTitle(field.key).toLowerCase()}`;
  }
  const plain =
    field.required ||
    ["description", "expression", "title", "at", "transition", "enter", "exit"].includes(field.key);
  return plain ? value.replaceAll("_", " ") : `${fieldTitle(field.key).toLowerCase()} ${value}`;
}
