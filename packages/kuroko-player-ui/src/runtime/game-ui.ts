// What a game's own TSX works with: the module `kuroko/ui`. The kuroko
// command gives games these declarations, so this file imports only `nsh`.

import type { JSX, ViewRef } from "nsh";

/** A value of a script variable, or what crosses `@call`. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/** The kinds of assets an argument can be, with the folder in `assets/` each is in. */
export type AssetKind = "bg" | "cg" | "prop" | "ui" | "mask" | "bgm" | "bgs" | "se" | "voice" | "video";

// The content that screens show and writers keep: `data/<collection>/*.yaml`

/** An asset that a record names. */
export interface NamedAsset {
  /** What the record calls it. */
  key: string;
  /** Its address, as for `<Image src>`; `null` while its file is still to be made. */
  src: string | null;
}

/**
 * What the records of each collection have, by the name of the collection. The kuroko command fills it in from what the
 * calls of a game declare, so that a screen is checked against that.
 */
export interface Collections {}

// Screens and functions of `@call`

/** What a screen called with `@call ui:Name(...)` gets. */
export interface CallProps {
  /** The arguments, checked against `args_schema`. */
  args: { [name: string]: Json };
  /** The story's variables when it was called, by name. Changing them changes nothing. */
  variables: { [name: string]: Json };
  /** The language the story is told in, such as `ja`. */
  language: string;
  /**
   * The address of an asset of the game by the name scripts have for it, as an argument of the type `asset` gives it:
   * `asset("cg", String(props.args.picture))` for `<Image src>`. `null` where its file is still to be made.
   */
  asset: (kind: AssetKind, key: string) => string | null;
  /**
   * The records of a collection, in their order: `records("stations")`. Their texts are in the language of the story,
   * or as they were written where nobody translated them. An optional field that a record leaves out is not there.
   * Changing them changes nothing.
   */
  records: <C extends keyof Collections>(collection: C) => readonly Collections[C][];
  /** One of them by its id, as an argument of the type `ref` gives it; `null` where there is none. */
  record: <C extends keyof Collections>(collection: C, id: string) => Collections[C] | null;
  /** Ends the call with a JSON value. The story goes on when it fits `returns_schema`. */
  complete: (value?: Json) => void;
  /** Puts a control within reach of a game controller, which can go to nothing else on the screen. */
  reach: Reach;
  /** Reads something aloud, for a player who has the game do that: what the screen is about, and what changes on it. */
  say: (text: string) => void;
}

// Parts of the player that a file in `ui/` takes the place of. Each is the
// default export of its file. Where one fails, the player shows its own.

/** What a controller can go to. */
export interface Reached {
  /** Spread it on the control, beside its own `onPress`. */
  props: { ref?: (view: ViewRef) => void; onFocusIn?: () => void; onFocusOut?: () => void };
  press: () => void;
  /** Whether a controller is at it: it needs a ring then, as `focus-visible:` gives it one for the keyboard. */
  marked: () => boolean;
}

/**
 * Puts a control within reach of a game controller: the directions go to it, and the button that chooses calls `run`.
 * `slide` takes the directions left and right, for a control with a value: 1 is a step to the right. Call it once for
 * each control, in the body of the component.
 */
export type Reach = (
  run: () => void,
  options?: {
    enabled?: () => boolean;
    slide?: (by: 1 | -1) => void;
    /** What it is, for a player who has the game read aloud. */
    label?: () => string;
    /** Its value: read after the label, and again as it changes. */
    state?: () => string;
  },
) => Reached;

/** What every part of the player gets. What is a function follows the story and the player: call it in the JSX. */
export interface PartProps {
  /** The story's variables, `persistent.` ones included: on the title screen those tell what was reached before. */
  variables: () => { [name: string]: Json };
  /** The language the story is told in, such as `ja`; follows the player's choice. */
  language: () => string;
  /** Puts a control within reach of a game controller. */
  reach: Reach;
  /** Reads something aloud, for a player who has the game do that. The story is read without it. */
  say: (text: string) => void;
  /** The room there is, in the interface's own points. `compact`: too narrow for two columns, as on an upright phone. */
  room: () => { width: number; height: number; compact: boolean };
}

/** Something the player can do here, with its name in their language. */
export interface Action {
  /** Which one it is; the props say which there are. */
  id: string;
  label: string;
  /** Turned on, such as auto mode, or the page that is open. */
  on: boolean;
  enabled: boolean;
  run: () => void;
}

/** How words are drawn that keep the script's own colors, sizes, waves and ruby. */
export interface WordsStyle {
  /** The color, as a `text-*` class; by default the theme's `text-dialogue-foreground`. */
  color?: string;
  /** In interface points; by default the theme's `dialogue_font_size`. */
  size?: number;
  lineHeight?: number;
  /** Leaves out the mark after the last word that says the line is over. */
  mark?: false;
}

/** One value that `theme.json` has the HUD show. */
export interface Readout {
  /** Its name in the language of the story. */
  label: string;
  value: Json;
}

/** What `ui/HudOverlay.tsx` gets. */
export interface HudProps extends PartProps {
  /** The values that `hud.items` of `theme.json` name, as they are now. They only show: the script changes them. */
  readouts: () => Readout[];
}

/** What `ui/TitleScreen.tsx` gets: the first screen, over the whole window. */
export interface TitleProps extends PartProps {
  /** The game's title in the language of the story. */
  title: () => string;
  /** The version in `kuroko.json`. */
  version: string;
  /** The picture `assets/bg/title.*`, for `<Image src>`. */
  picture: string | null;
  /**
   * What can be done, in the order of the player's own menu: `continue` where there is a save, `start`, `load`,
   * `settings`, `gallery` and `map` where the game has them, and `quit` once a controller is used on a desktop.
   */
  actions: () => Action[];
}

/** Who says a line. */
export interface Speaker {
  /** The character's id; `null` for a name without a card. */
  id: string | null;
  name: string;
  /** The character's `theme_color`. */
  color: string | null;
}

/** What `ui/DialogueBox.tsx` gets: the dialogue over the stage. A press beside its controls reads on. */
export interface DialogueProps extends PartProps {
  /** Who speaks; `null` while the story is told. */
  speaker: () => Speaker | null;
  /**
   * The words, written at the player's speed, with the second language under them. Put them where they belong. The
   * player may have them up to twice as large as the theme or `style` says: leave them room to grow.
   */
  words: (style?: WordsStyle) => JSX.Element;
  /**
   * The face that belongs beside the words, drawn as a square of `size` interface points; `null` where there is none.
   * One whose picture is missing has a placeholder.
   */
  face: () => ((size: number) => JSX.Element) | null;
  /** The whole line without its styles. */
  text: () => string;
  /** The line is written and waits for the player. */
  finished: () => boolean;
  /** The player has read this line before. */
  read: () => boolean;
  /** How solid the player wants what lies under the words, from 0 to 1. */
  opacity: () => number;
  /**
   * The quick actions: `save`, `load`, `quickSave`, `quickLoad`, `previousChoice`, `nextChoice`, `auto`, `skip`,
   * `backlog`, `glossary` where the game has one, `hide`, `settings`.
   */
  actions: () => Action[];
}

/**
 * What `ui/SpeechBubble.tsx` gets: what is said in `@mode bubble`. It is as large as its words, and the player puts it
 * beside who speaks; what nobody on the stage says stands at its foot. The quick actions stand by themselves.
 */
export interface BubbleProps extends PartProps {
  /** Who speaks; `null` while the story is told. */
  speaker: () => Speaker | null;
  /** The words, as in the dialogue box. */
  words: (style?: WordsStyle) => JSX.Element;
  /** The whole line without its styles. */
  text: () => string;
  /** The line is written and waits for the player. */
  finished: () => boolean;
  /** The player has read this line before. */
  read: () => boolean;
  /** How solid the player wants what lies under the words, from 0 to 1. */
  opacity: () => number;
  /**
   * Which side of it the speaker is at, and where along that side they are, in interface points from its left or its
   * top; `null` for what nobody on the stage says. Its tail goes there, up to 12 points out of it.
   */
  tail: () => { side: "left" | "right" | "top"; at: number } | null;
}

/** A message of a conversation. */
export interface ChatMessage {
  /** Who wrote it; `null` for what the story tells. */
  speaker: Speaker | null;
  /** It is from whoever's phone it is: `as=` of `@mode chat`. */
  own: boolean;
  /** What it says without its styles. */
  text: string;
  /** What it says as the script styles it, with the second language under it. */
  words: (style?: WordsStyle) => JSX.Element;
}

/**
 * What `ui/ChatScreen.tsx` gets: the conversation of `@mode chat`, over the stage. The quick actions stand at the foot
 * of the stage by themselves, and a menu over it.
 */
export interface ChatProps extends PartProps {
  /** The latest messages, the newest last. */
  messages: () => ChatMessage[];
  /** Everybody who wrote, but whose phone it is. */
  others: () => Speaker[];
  /** The newest message waits for the player. */
  finished: () => boolean;
  /** How solid the player wants what lies under the words, from 0 to 1. */
  opacity: () => number;
}

/** One option of `@choice`. */
export interface ChoiceOption {
  /** Its words without their styles. */
  text: string;
  /** Its words as the script styles them, with the second language under them. */
  words: (style?: WordsStyle) => JSX.Element;
  /** `disabled_if` does not hold. */
  enabled: boolean;
  /** Why it is not enabled. */
  hint: string | null;
  /** The player has chosen it before. */
  chosen: boolean;
  /** It is taken when the time is over. */
  fallback: boolean;
  /** Takes it. Only the first counts. */
  choose: () => void;
}

/** The time that is left for a choice. */
export interface TimeLeft {
  /** In whole seconds. */
  seconds: number;
  /** From 1 at the start to 0 at the end. */
  part: number;
}

/** What `ui/ChoiceList.tsx` gets: the options of one `@choice`. The keys 1 to 9 choose without its help. */
export interface ChoiceProps extends PartProps {
  options: ChoiceOption[];
  /**
   * The time that is left; `null` where there is no limit, in the script or by the player's settings. It stands still
   * while something lies over the story. At its end the player takes the `fallback` by itself.
   */
  time: () => TimeLeft | null;
}

/** A page of the menu. */
export type PageName = "save" | "load" | "backlog" | "settings" | "gallery" | "map" | "glossary";

/** A save, as a slot shows it. */
export interface SavedGame {
  /** Where it is: what it was saved in, `quick`, or `auto-1` to `auto-3`, which the game itself writes. */
  slot: string;
  /** When it was made, as `Date` takes it. */
  time: number;
  /** The title of the scene. */
  scene: string;
  /** The line it was made at. */
  summary: string;
  /** What the player wrote about it. */
  note: string;
  /** It can be neither replaced nor deleted. */
  locked: boolean;
  /** The stage of that moment, `width` points wide. */
  picture: (width: number) => JSX.Element;
}

/** A line that was said. */
export interface PastLine {
  speaker: string | null;
  text: string;
  /** Plays its voice again; `null` without one. */
  replay: (() => void) | null;
  /** Goes back to it; `null` for the current one. */
  back: (() => void) | null;
}

/** What the player has seen and reached. */
export interface GalleryView {
  /** The scenes that can be read again, for `replay`. One not open yet has neither title nor picture. */
  replays: { title: string | null; picture: string | null; open: boolean }[];
  /** A picture not seen yet has no `picture`. */
  images: { picture: string | null; description: string | null; unlocked: boolean }[];
  /**
   * The pictures as `kuroko.json` groups them, by their places in `images`: every one is in one group, many alone. A
   * title is there once one of its pictures was seen.
   */
  groups: { title: string | null; images: number[] }[];
  endings: { title: string | null; reached: boolean }[];
  /** The music heard so far, for `playMusic`. */
  music: { key: string; title: string; composer: string | null }[];
  /** How many pieces there are. */
  musicCount: number;
}

/** The words of the story that can be looked up. */
export interface GlossaryView {
  /** Those the player has met, by title. */
  entries: {
    title: string;
    /** What it says without its styles, a paragraph each. */
    text: string[];
    /** Shows it over the page, as the player does. */
    open: () => void;
  }[];
  /** How many there are. */
  count: number;
}

/** What the settings change. */
export interface Preferences {
  /** Characters per second; 0 shows text at once. */
  text_speed: number;
  auto_delay_ms: number;
  skip_unread: boolean;
  /** Volumes go from 0 to 1. */
  master_volume: number;
  bgm_volume: number;
  bgs_volume: number;
  se_volume: number;
  voice_volume: number;
  /** Advancing cuts the voice off; the game's choice when `null`. */
  voice_interrupt: boolean | null;
  /** By character id. */
  voices: { [id: string]: { volume: number; muted: boolean } };
  /** The language the story is told in; the scripts' when `null`. */
  language: string | null;
  /** A second language, shown under the first. */
  subtitles: string | null;
  /** The game saves by itself at menus, at new scenes and when it is left. */
  autosave: boolean;
  /** Skipping goes on once an option is chosen. */
  skip_after_choice: boolean;
  /** The size of the story's text, from 0.75 to 2 times the theme's. */
  text_scale: number;
  /** One of the theme's `reader_fonts`; the theme's own font when `null`. */
  font: string | null;
  /** How solid the dialogue box is, from 0 to 1. */
  box_opacity: number;
  /** The time for a choice, as a multiple of the script's, up to 10; 0 for no limit. */
  choice_time: number;
  /** A voice of the device reads aloud what is on the screen: which one, `null` for the usual, and how fast from 0.5 to 3. */
  self_voicing: { on: boolean; voice: string | null; speed: number };
  /** Volume of the interface's sounds. */
  interface_volume: number;
  /** The keys the player chose, by action, as `nsh/keymap` writes them; an empty one is none. */
  keys: { [action: string]: string };
  /** The buttons of a controller the player chose, by action, such as `right_shoulder`; an empty one is none. */
  buttons: { [action: string]: string };
}

/** The map of the story, with a place for each part as the player's own map has it. */
export interface MapView {
  parts: {
    /** `null` for a part not read yet, of which nothing is told. */
    id: string | null;
    title: string | null;
    /** The title of its scene, where it has one of its own. */
    scene: string | null;
    /** What it began with at the last visit. */
    said: string | null;
    picture: string | null;
    endings: { title: string | null; reached: boolean }[];
    /** How many ways lead from here to parts not read yet. */
    open: number;
    /** The player can go back there. */
    revisit: boolean;
    /** The story is here now. */
    here: boolean;
    x: number;
    y: number;
  }[];
  /** By their places in `parts`. The story comes back from a `call`. */
  ways: { from: number; to: number; call: boolean }[];
  /** How large a part's place is, and how large they are together. */
  card: { width: number; height: number };
  size: { width: number; height: number };
  /** How many parts the player has read, and how many there are. */
  seen: number;
  count: number;
}

/** What `ui/GameMenu.tsx` gets: the menu over the story or the title, and all its pages. Escape closes it. */
export interface MenuProps extends PartProps {
  /** The page that is open. */
  page: () => PageName;
  /** The pages there are now. The open one is `on`. */
  pages: () => Action[];
  /** The player's own content of the open page: slots, settings, the backlog, the gallery, the map or the glossary. */
  content: () => JSX.Element;
  /** The menu lies over the story, not over the title screen. */
  inStory: () => boolean;
  close: () => void;
  /** Leaves the story, and asks first. */
  toTitle: () => void;

  // For pages of its own

  /** The saves there are. */
  saves: () => SavedGame[];
  /** Saves into a slot, over what is in it. A slot is any short word, such as `1`. */
  save: (slot: string) => void;
  /** Loads a slot, and asks first where that would lose something. */
  load: (slot: string) => void;
  /** Deletes a save, without asking. */
  remove: (slot: string) => void;
  /** Writes a note on a save or locks it. Not in the slots the game itself writes: `quick` and `auto-1` to `auto-3`. */
  mark: (slot: string, mark: { note?: string; locked?: boolean }) => void;
  /** What was said, newest last. */
  backlog: () => PastLine[];
  gallery: () => GalleryView;
  /** Reads a scene of the gallery again, by its place in `replays`. The menu closes, and is back at its end. */
  replay: (index: number) => void;
  /** The map of the story as far as the player may see it; `null` in a game without one. */
  map: () => MapView | null;
  /** Goes back to a part of the map, by its `id`, and asks first where that would lose something. */
  revisit: (id: string) => void;
  glossary: () => GlossaryView;
  /** The key of the piece the player listens to; `null` while the usual music plays. */
  playing: () => string | null;
  /** Plays a piece the gallery lists, or the usual music again. That is back by itself when the page is left. */
  playMusic: (key: string | null) => void;
  preferences: () => Preferences;
  /** Changes some of the settings. They apply at once and are kept. */
  setPreferences: (change: Partial<Preferences>) => void;
}

/** The default export of the module of a `ui:` call. */
export type CallScreen = (props: CallProps) => JSX.Element;
/** What a `logic:name` call runs: the export `name` of its module. */
export type CallFunction = (args: { [name: string]: Json }) => Json | undefined | Promise<Json | undefined>;
/** The default export of `ui/HudOverlay.tsx`. */
export type HudOverlay = (props: HudProps) => JSX.Element;
/** The default export of `ui/TitleScreen.tsx`. */
export type TitleScreen = (props: TitleProps) => JSX.Element;
/** The default export of `ui/DialogueBox.tsx`. */
export type DialogueBox = (props: DialogueProps) => JSX.Element;
/** The default export of `ui/SpeechBubble.tsx`. */
export type SpeechBubble = (props: BubbleProps) => JSX.Element;
/** The default export of `ui/ChatScreen.tsx`. */
export type ChatScreen = (props: ChatProps) => JSX.Element;
/** The default export of `ui/ChoiceList.tsx`. */
export type ChoiceList = (props: ChoiceProps) => JSX.Element;
/** The default export of `ui/GameMenu.tsx`. */
export type GameMenu = (props: MenuProps) => JSX.Element;

/** What a game's compiled UI calls when it is loaded. The kuroko command writes the module that does. */
export interface CustomUiApi {
  screen(target: string, component: CallScreen): void;
  function(target: string, run: CallFunction): void;
  hud(component: HudOverlay): void;
  title(component: TitleScreen): void;
  dialogue(component: DialogueBox): void;
  bubble(component: SpeechBubble): void;
  chat(component: ChatScreen): void;
  choices(component: ChoiceList): void;
  menu(component: GameMenu): void;
}
