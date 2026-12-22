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
  at: "Place",
  scale: "Scale",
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

/** The form of a directive, or what is wrong with it. */
export function readCard(source: string): Card | string {
  try {
    return StudioScript.card(source) as unknown as Card;
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
}

/** The values a card shows without being opened: the ones that are written, the plainest first. */
export function summary(card: Card): { key: string; text: string; strong: boolean }[] {
  const written = card.fields.filter((field) => field.value !== null && field.value !== "");
  return written.map((field) => ({ key: field.key, text: say(field), strong: field.required }));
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
