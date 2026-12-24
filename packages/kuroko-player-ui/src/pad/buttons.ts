// The buttons of a controller: what each does in the story, and what is written on it.

import type { KeyAction } from "../keys";
import type { Preferences } from "../runtime/game-ui";
import type { IconName } from "../ui/Icon";

/** A button by its place, as `kuroko-input` names it. */
export type PadButton =
  | "south"
  | "east"
  | "west"
  | "north"
  | "left_shoulder"
  | "right_shoulder"
  | "left_trigger"
  | "right_trigger"
  | "select"
  | "start"
  | "left_stick"
  | "right_stick"
  | "up"
  | "down"
  | "left"
  | "right";

/** Whose names and signs are on the buttons. */
export type PadFamily = "xbox" | "playstation" | "nintendo";

/** What happens on a controller, as `kuroko-input` tells it. */
export type PadEvent =
  | { type: "down"; button: PadButton; repeat: boolean; family: PadFamily }
  | { type: "up"; button: PadButton }
  | { type: "lost" };

/** What an action of the story has as its button until the player says otherwise; empty for none. */
const USUAL: Readonly<Partial<Record<KeyAction, PadButton | "">>> = {
  back: "left_shoulder",
  previousChoice: "",
  nextChoice: "",
  skip: "right_shoulder",
  auto: "north",
  hide: "west",
  save: "",
  load: "",
  quickSave: "",
  quickLoad: "",
  backlog: "left_trigger",
  glossary: "select",
  map: "",
  settings: "",
  voicing: "left_stick",
  describe: "right_stick",
};

/** The actions that can have a button. Reading on always has the one that chooses. */
export const PAD_ACTIONS = Object.keys(USUAL) as KeyAction[];

/** The button of an action; empty for none. */
export const buttonOf = ({ buttons }: Preferences, action: KeyAction): string => buttons[action] ?? USUAL[action] ?? "";

/** The button that chooses and reads on, and the one that goes back: each maker's players know them by their names. */
export const roles = (family: PadFamily): { choose: PadButton; back: PadButton } =>
  family === "nintendo" ? { choose: "east", back: "south" } : { choose: "south", back: "east" };

/** What always does the same, so that nobody can lock themselves out. */
export const isFixed = (button: PadButton): boolean =>
  ["south", "east", "start", "up", "down", "left", "right"].includes(button);

/** The settings' `buttons` once `action` has `button`. Another action that had it takes the old one. */
export function withButton(preferences: Preferences, action: KeyAction, button: PadButton): Preferences["buttons"] {
  const buttons = { ...preferences.buttons };
  const set = (action: KeyAction, button: string) => {
    if (button === USUAL[action]) delete buttons[action];
    else buttons[action] = button;
  };
  const other = PAD_ACTIONS.find((other) => other !== action && buttonOf(preferences, other) === button);
  if (other !== undefined) set(other, buttonOf(preferences, action));
  set(action, button);
  return buttons;
}

/** What is on a button: words, or a drawing with a name. */
export interface Sign {
  words: string;
  icon?: IconName;
  /** It is one of the round ones. */
  round: boolean;
}

const FACES = ["south", "east", "west", "north"] as const;
const REST = ["left_shoulder", "right_shoulder", "left_trigger", "right_trigger", "select", "start", "left_stick", "right_stick"] as const;

const signs = (faces: readonly (string | [string, IconName])[], rest: readonly string[]): Record<string, Sign> => ({
  ...Object.fromEntries(
    FACES.map((button, at) => {
      const face = faces[at]!;
      return [button, typeof face === "string" ? { words: face, round: true } : { words: face[0], icon: face[1], round: true }];
    }),
  ),
  ...Object.fromEntries(REST.map((button, at) => [button, { words: rest[at]!, round: false }])),
});

const SIGNS: Readonly<Record<PadFamily, Record<string, Sign>>> = {
  xbox: signs(["A", "B", "X", "Y"], ["LB", "RB", "LT", "RT", "View", "Menu", "LS", "RS"]),
  playstation: signs(
    [["Cross", "close"], ["Circle", "circle"], ["Square", "square"], ["Triangle", "triangle"]],
    ["L1", "R1", "L2", "R2", "Create", "Options", "L3", "R3"],
  ),
  nintendo: signs(["B", "A", "Y", "X"], ["L", "R", "ZL", "ZR", "−", "+", "LS", "RS"]),
};

/** What is on `button` of a controller; `null` for a direction or none. */
export const signOf = (family: PadFamily, button: string): Sign | null => SIGNS[family][button] ?? null;
