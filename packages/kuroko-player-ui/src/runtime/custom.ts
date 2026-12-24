// A game's own TSX: the screens and functions of `ui/extensions.json`, and
// the files of `ui/` that take the place of a part of the player.

import type {
  CallFunction,
  CallScreen,
  ChatScreen,
  ChoiceList,
  CustomUiApi,
  DialogueBox,
  GameMenu,
  HudOverlay,
  SpeechBubble,
  TitleScreen,
} from "./game-ui";

export type {
  Action,
  BubbleProps,
  CallFunction,
  CallProps,
  CallScreen,
  ChatMessage,
  ChatProps,
  ChatScreen,
  ChoiceList,
  ChoiceOption,
  ChoiceProps,
  CustomUiApi,
  DialogueBox,
  DialogueProps,
  GalleryView,
  GameMenu,
  GlossaryView,
  HudOverlay,
  HudProps,
  MapView,
  MenuProps,
  PartProps,
  PastLine,
  Reach,
  Reached,
  SavedGame,
  SpeechBubble,
  TimeLeft,
  TitleProps,
  TitleScreen,
  WordsStyle,
} from "./game-ui";

/** The parts of the player that a game may bring itself; `null` where the player's own stays. */
export interface Parts {
  /** `ui/HudOverlay.tsx` */
  hud: HudOverlay | null;
  /** `ui/TitleScreen.tsx` */
  title: TitleScreen | null;
  /** `ui/DialogueBox.tsx` */
  dialogue: DialogueBox | null;
  /** `ui/SpeechBubble.tsx` */
  bubble: SpeechBubble | null;
  /** `ui/ChatScreen.tsx` */
  chat: ChatScreen | null;
  /** `ui/ChoiceList.tsx` */
  choices: ChoiceList | null;
  /** `ui/GameMenu.tsx` */
  menu: GameMenu | null;
}

/** What a game brings: screens and functions by their `@call` target, and parts. */
export interface CustomUi extends Parts {
  screens: ReadonlyMap<string, CallScreen>;
  functions: ReadonlyMap<string, CallFunction>;
  /** They run somewhere else, not in this host: here the story goes on with their mock values. */
  elsewhere?: boolean;
}

const NO_PARTS: Parts = { hud: null, title: null, dialogue: null, bubble: null, chat: null, choices: null, menu: null };

export const NO_CUSTOM_UI: CustomUi = { screens: new Map(), functions: new Map(), ...NO_PARTS };

/** For a host that does not run what a game brings. */
export const STAND_INS: CustomUi = { ...NO_CUSTOM_UI, elsewhere: true };

/** Collects what a game registers. */
export function collector(): { api: CustomUiApi; ui: CustomUi } {
  const screens = new Map<string, CallScreen>();
  const functions = new Map<string, CallFunction>();
  const ui = { screens, functions, ...NO_PARTS };
  const part =
    <K extends keyof Parts>(name: K) =>
    (component: NonNullable<Parts[K]>) => {
      (ui as Parts)[name] = component;
    };
  const api: CustomUiApi = {
    screen: (target, component) => void screens.set(target, component),
    function: (target, run) => void functions.set(target, run),
    hud: part("hud"),
    title: part("title"),
    dialogue: part("dialogue"),
    bubble: part("bubble"),
    chat: part("chat"),
    choices: part("choices"),
    menu: part("menu"),
  };
  return { api, ui };
}
