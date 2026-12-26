// The JSON of `kuroko-runtime` and `kuroko-vm`: the Rust types of the same
// names, field by field.

import type { AudioBusConfig, AudioCommand } from "kuroko-web-audio";

import type { Json, Preferences, Speaker } from "./game-ui";

export type { AudioBusConfig, AudioCommand, Json, Preferences, Speaker };

// The game

export interface GameInfo {
  id: string;
  title: string;
  version: string;
  /** The language scripts are written in. */
  locale: string;
  /** The language the story is told in. */
  language: string;
  /** The languages it can be told in, the scripts' first; `name` is what each calls itself. */
  languages: { tag: string; name: string }[];
  stage: { width: number; height: number; fit_mode: FitMode };
  theme: ThemeInfo;
  hud: "top-left" | "top-right" | "bottom-left" | "bottom-right";
  /** `ui/HudOverlay.tsx` takes the place of the built-in HUD. */
  custom_hud: boolean;
  /** The game has TSX modules of its own. */
  custom_ui: boolean;
  /** The background of the title screen. */
  title_image: string | null;
  /** The font files of the game, those its theme names first. */
  fonts: string[];
  /** The programs of the game's own screen effects (`assets/effects/*.wgsl`), by name. */
  effects: Record<string, string>;
  /** The programs of its own transitions (`assets/transitions/*.wgsl`), by name. */
  transitions: Record<string, string>;
  /** What falls and floats over the stage by name: rain, snow, sakura, dust and the game's own. */
  particles: Record<string, Particles>;
  /** `bubble`: where a bubble points to on their sprite, from 0 at its left and top to 1. */
  cast: { id: string; name: string; color: string; bubble: [number, number] }[];
  voiced: boolean;
  gallery: boolean;
  /** There is a map of the story. */
  flowchart: boolean;
  /** The words the game has for the menus in its language, by key. */
  menu: Record<string, string>;
  /** There are words to look up. */
  glossary: boolean;
  /** A menu gives the player only so much time. */
  timed: boolean;
  /** What lies beside the game to change it or add to it, used or not. */
  packs: PackState[];
  /** The game says where newer versions of it are. */
  updates: boolean;
}

/** A patch or extra content. */
export interface PackState {
  id: string;
  title: string;
  version: string | null;
  /** Why it is not used: for the player, and for its author. */
  problem: { kind: "stranger" | "other_game" | "other_version" | "newer" | "broken"; message: string } | null;
}

export type FitMode = "letterbox" | "cover_safe";

/** `theme.json` with every value filled in. */
export interface ThemeInfo {
  preset: string;
  accent: string;
  dialogue_bg: string;
  dialogue_text: string;
  nameplate_bg: string;
  radius_px: number;
  backdrop_blur_px: number;
  /** A family, or a font file of the game. */
  font_family: string;
  /** The same for headings. */
  title_font_family: string;
  dialogue_font_size: number;
  line_height: number;
  /** What the menus have otherwise than the preset. */
  menu: MenuColors;
  dialogue_position: "bottom" | "center" | "top";
  dialogue_width_px: number;
  /** How many lines of text the box always has room for. */
  dialogue_lines: number;
  boxes: Boxes;
  /** Where the parts of the screens are, for those that the theme moves. */
  layout: { [part in PartName]?: PartLayout };
  /** The game's name on the title screen: its color, and how large it is; `null` as the player has it. */
  title_text: string | null;
  title_font_size: number | null;
  /** Under the options of a menu, and their words; `null` as the dialogue box has them. */
  choice_bg: string | null;
  choice_text: string | null;
  /** Other families or font files the player can read the story in. */
  reader_fonts: string[];
  /** What scripts set words in with `{font=<name>}`: families or font files, by name. */
  fonts: { [name: string]: string };
  /** Where the face of who speaks stands beside the words, and how large it is. */
  face_side: "left" | "right";
  face_size_px: number;
  /** Under what is said. */
  shadow: { color: string; x: number; y: number; blur: number } | null;
  /** Around what is said; never beside a shadow. */
  glow: { color: string; blur: number } | null;
  /** Around the letters of a line. */
  outline: { color: string; width: number } | null;
  /** The color of what was read or chosen before; `null` where it looks like the rest. */
  read_text: string | null;
  /** The files of the interface's sounds. */
  sounds: Partial<Record<InterfaceSound, string>>;
}

/** What the interface makes a sound for. */
export type InterfaceSound = "move" | "press" | "open" | "close";

export interface MenuColors {
  background?: string;
  foreground?: string;
  card?: string;
  muted?: string;
  muted_foreground?: string;
  border?: string;
  /** A file of the game, over the whole window. */
  picture?: string;
}

/** A part of the screens that a theme can move. */
export type PartName = "title" | "title_menu" | "dialogue" | "nameplate" | "choices" | "menu";

/** What a part keeps to. */
export type Anchor = "top-left" | "top" | "top-right" | "left" | "center" | "right" | "bottom-left" | "bottom" | "bottom-right";

/** Where a part is, in points of a window of 1280 × 720. */
export interface PartLayout {
  anchor?: Anchor;
  /** From the edges it keeps to, or to the right of and below the middle. */
  offset?: [number, number];
  width?: number;
}

/** Pictures in place of the drawn boxes. */
export interface Boxes {
  dialogue?: BoxImage;
  nameplate?: BoxImage;
  choice?: BoxImage;
  /** Under each of what the title screen offers. */
  button?: BoxImage;
  /** A file of the game in the place of its name on the title screen. */
  logo?: string;
}

export interface BoxImage {
  /** A file of the game. */
  image: string;
  /** How much of each edge of the picture is not stretched, in its pixels. */
  slice_px: number;
  /** How wide those edges are shown; as they are when absent. */
  edge_px?: number;
}

// The stage

export interface StageSnapshot {
  width: number;
  height: number;
  fit_mode: FitMode;
  backdrop: Backdrop | null;
  /** A looping video over the background. */
  video: { key: string; path: string | null } | null;
  characters: CharacterSnapshot[];
  /** Drawn as characters are; `z` counts both. Absent when there are none. */
  props?: CharacterSnapshot[];
  /** `roll` is how far it leans to the right, in degrees; absent where it is upright. */
  camera: { zoom: number; x: number; y: number; roll?: number };
  /** What repeats on the camera. */
  camera_animation?: AnimationSnapshot;
  effects: { name: string; intensity: number }[];
}

/** The characters and the props of a stage. */
export const spritesOf = (stage: StageSnapshot): readonly CharacterSnapshot[] =>
  stage.props === undefined ? stage.characters : [...stage.characters, ...stage.props];

export interface Backdrop {
  kind: "bg" | "cg";
  key: string;
  description: string | null;
  path: string | null;
}

/** A model, and what it does for the look that somebody has. */
export interface ModelSnapshot {
  file: string;
  /** The motion it goes on with. */
  idle?: string;
  /** What it does over that. One comes back from it unless it says otherwise. */
  motions?: { name: string; end?: "rest" | "stay" | "repeat" }[];
  parameters?: Record<string, number>;
  skin?: string;
  /** What opens its mouth and closes its eyes, where the card says. */
  mouth?: ModelSlide[];
  blink?: ModelSlide[];
}

export interface ModelSlide {
  parameter: string;
  from?: number;
  to?: number;
}

export interface CharacterSnapshot {
  /** The character's id, or `prop:` and the key. */
  id: string;
  /** A thing on stage: its name is its key, and it has no expression. */
  prop?: boolean;
  name: string;
  color: string;
  expression: string;
  /** What they wear and how they stand, when their card has more than one way. */
  outfit?: string;
  pose?: string;
  /** The model they are, on a stage that can show it. */
  model?: ModelSnapshot;
  /** From bottom to top; none means a placeholder. */
  layers: string[];
  /** Where the left and the top of each are on the lowest one, in pixels of that; `null` for one over the whole. */
  offsets?: ([number, number] | null)[];
  placeholder: string | null;
  facing: "left" | "right";
  /** Where the anchor is on stage, from 0 to 1. */
  x: number;
  y: number;
  /** The point of the sprite there, from 0 to 1. */
  anchor_x: number;
  anchor_y: number;
  scale: number;
  flip: boolean;
  z: number;
  /** 1 for full light; less while someone else speaks. */
  brightness: number;
  speaking: boolean;
  /** How far it is turned about its anchor, in degrees; clockwise is positive. */
  rotate?: number;
  /** From 0 to 1; 1 where it says nothing. */
  opacity?: number;
  /** The color theirs are multiplied by. */
  tint?: string;
  /** How it lies over what is behind it. */
  blend?: "add" | "multiply" | "screen";
  /** Lasting effects on it alone. */
  effects?: { name: string; intensity: number }[];
  /** What repeats on it. */
  animation?: AnimationSnapshot;
  /** The pictures that follow one another, `rate` in a second; `layers` has the first of them. */
  frames?: { files: string[]; rate: number; /** The last one stays. */ once?: boolean };
  /** What lies over the layers as they speak: the mouth hardly open first, wide open last. */
  mouth?: string[];
  /** What lies over the layers as they blink: the eyes half closed first, closed last. */
  blink?: string[];
}

/** A value at a time in milliseconds. */
export interface Key<T> {
  at: number;
  value: T;
  /** The curve that leads to it from the key before. */
  ease: string;
}

/** What is added to where something stands, and what its size, its opacity and its colors are multiplied by, over time. */
export interface Keyframes {
  duration_ms: number;
  loop?: boolean;
  /** In widths of the stage. */
  x?: Key<number>[];
  /** In heights of the stage. */
  y?: Key<number>[];
  scale?: Key<number>[];
  rotate?: Key<number>[];
  opacity?: Key<number>[];
  tint?: Key<string>[];
}

/** An animation that repeats. */
export interface AnimationSnapshot {
  name: string;
  keyframes: Keyframes;
}

/** What falls and floats over the stage. Lengths are in heights of the stage; pairs are two ends of a range. */
export interface Particles {
  /** The pictures the pieces have, in turn; `shape` without any. */
  pictures: string[];
  shape: "streak" | "flake" | "petal" | "mote";
  /** How many there are at full strength. */
  amount: number;
  /** How far they go in a second, to the right and down. */
  drift: [number, number];
  speed: [number, number];
  sway: number;
  sway_ms: number;
  /** Degrees a second. */
  spin: number;
  tumble: boolean;
  size: [number, number];
  /** 0 is where the characters stand, 1 is at the reader and -1 as far behind. */
  depth: [number, number];
  colors: [string, string];
  /** Farthest from the characters, and beside them. */
  opacity: [number, number];
  glint: number;
  glow: boolean;
}

/** How one change of the stage is animated. */
export type StageCue =
  | { cue: "backdrop"; transition: string; /** The picture a `rule` follows. */ mask?: string; duration_ms: number }
  | { cue: "enter"; character: string; animation: string; duration_ms: number }
  | { cue: "exit"; character: CharacterSnapshot; animation: string; duration_ms: number }
  | { cue: "move"; character: string; duration_ms: number; ease: string }
  /** An animation that plays once. The snapshot is where it ends: it says how far away from there they are. */
  | { cue: "animate"; /** A character, a prop or `camera`. */ on: string; keyframes: Keyframes }
  | { cue: "camera"; duration_ms: number }
  | { cue: "shake"; intensity: number; duration_ms: number }
  | { cue: "effect"; name: string; /** The one it is on; none for the stage. */ on?: string; duration_ms: number }
  | { cue: "burst"; name: string; on?: string; intensity: number; duration_ms: number };

/** One step of staging. */
export interface Frame {
  /** The stage once the step is done. */
  snapshot: StageSnapshot;
  cues: StageCue[];
  /** What the host plays; nothing where the runtime plays the sound itself. */
  audio: AudioCommand[];
  /** How long until the next frame. */
  hold_ms: number;
  /** No other frame follows. */
  last: boolean;
}

// The beat

export interface TextRun {
  text: string;
  speed?: number;
  size?: number;
  color?: string;
  shake?: boolean;
  wave?: boolean;
  ruby?: string;
  bold?: boolean;
  italic?: boolean;
  /** One of the theme's `fonts`. */
  font?: string;
  /** The entry of the glossary it leads to. */
  term?: string;
}

/** Something between two characters; `at` counts Unicode scalar values. */
export type TextMark = { at: number } & ({ kind: "pause"; ms: number | null } | { kind: "cue" });

export interface Voice {
  key: string;
  path: string | null;
  character: string | null;
}

/** The face of who speaks, beside what they say. */
export interface FaceView {
  /** The character's id. */
  character: string;
  expression: string;
  /** The model they are, on a stage that can show it. */
  model?: ModelSnapshot;
  /** From bottom to top; none means a placeholder. */
  layers: string[];
  /** Where the left and the top of each are on the lowest one, in pixels of that; `null` for one over the whole. */
  offsets?: ([number, number] | null)[];
  /** The square of them that is the face; all of it without one. */
  cut?: {
    /** Its middle, from 0 to 1 of the picture. */
    x: number;
    y: number;
    /** How high it is, as a part of the picture's height. */
    size: number;
  };
}

/** What is said, and the same in the player's second language where there is one. */
export interface Said {
  runs: TextRun[];
  subtitle?: TextRun[];
}

export interface PageLine extends Said {
  speaker: Speaker | null;
}

export interface LineBeat extends Said {
  type: "line";
  speaker: Speaker | null;
  marks: TextMark[];
  voice: Voice | null;
  face?: FaceView;
  /** The story goes on by itself once the line is shown. */
  auto_advance: boolean;
}

export interface OptionView extends Said {
  /** Its position in the script: what `choose` takes. */
  index: number;
  enabled: boolean;
  /** Why it is not. */
  hint: string | null;
  /** The player has chosen it before. */
  chosen: boolean;
}

export interface ChoiceBeat {
  type: "choice";
  prompt: PageLine | null;
  /** The face beside the prompt. */
  face?: FaceView;
  options: OptionView[];
  /** How long the player has, before their own setting, and the `index` of the option that is taken then. */
  limit?: { timeout_ms: number; default: number };
}

export interface CallBeat {
  type: "call";
  id: number;
  /** `ui:Name` or `logic:Name`. */
  target: string;
  kind: "ui" | "logic";
  module: string;
  args: { [name: string]: Json };
}

export interface WaitBeat {
  type: "wait";
  duration_ms: number;
  locked: boolean;
}

export interface VideoBeat {
  type: "video";
  key: string;
  path: string | null;
  skippable: boolean;
}

export interface EndedBeat {
  type: "ended";
  ending: string | null;
  title: string | null;
}

export type Beat = { type: "ready" } | LineBeat | ChoiceBeat | CallBeat | WaitBeat | VideoBeat | EndedBeat;

export interface HudValue {
  label: string;
  value: Json;
}

/** What the player sees besides the stage. */
export interface View {
  beat: Beat;
  mode: "adv" | "nvl" | "bubble" | "chat";
  /** Whose phone the messages of a `chat` are on: a character's id, or the name of somebody without a card. */
  own?: string;
  /** The full-screen page in `nvl` mode, the current line included. */
  page: PageLine[];
  hud: HudValue[] | null;
  /** The player has read this beat before. */
  seen: boolean;
  /** How many beats the player can go back. */
  rollback: number;
}

/** The way to the next beat, and the beat. */
export interface Step {
  frame: Frame;
  view: View;
  /** Everything is shown at once, as after a rollback. */
  instant: boolean;
  /** Problems in the script that were passed over. */
  notices: string[];
  /** How well a save was found again in the script. */
  level: "id" | "fingerprint" | "ordinal" | "label_start" | null;
  /** The game saves by itself now: the player came to a menu, or into another scene. */
  autosave: boolean;
}

export type Click = { type: "snapped"; frame: Frame } | { type: "settled" } | { type: "locked" };

// Menus

export interface BacklogEntry extends Said {
  /** How many beats back it is. */
  steps: number;
  speaker: Speaker | null;
  voice: Voice | null;
}

/** The map of the story, as far as the player may see it. */
export interface StoryMap {
  /** From the start of the story on. */
  parts: MapPart[];
  ways: MapWay[];
  /** How large a card is, in points. */
  card: [number, number];
  /** How much room all of it takes. */
  size: [number, number];
  /** How many parts the player has read, and how many there are. */
  seen: number;
  count: number;
  endings_seen: number;
  endings: number;
}

/** A part of the story. Of one not read yet nothing is told but where it is. */
export interface MapPart {
  /** For `revisit`; `null` for one not read yet. */
  id: string | null;
  title: string | null;
  /** The title of its scene, where it has one of its own. */
  scene: string | null;
  /** What it began with at the last visit. */
  said: string | null;
  picture: MapPicture | null;
  /** One not reached yet has no title. */
  endings: { title: string | null; reached: boolean }[];
  /** How many ways lead from here to parts not read yet. */
  open: number;
  /** The way back to the last visit is known. */
  revisit: boolean;
  /** The story is here now. */
  here: boolean;
  x: number;
  y: number;
}

/** What is behind everyone in a part of the story. */
export interface MapPicture {
  path: string | null;
  description: string | null;
}

/** A way from one part to another, by their places in `parts`. */
export interface MapWay {
  from: number;
  to: number;
  /** The story comes back from there. */
  call: boolean;
  over: [number, number][];
}

export interface Gallery {
  /** The scenes that can be read again; one not open yet tells nothing of itself. */
  replays: { title: string | null; picture: MapPicture | null; open: boolean }[];
  images: { key: string; description: string | null; path: string | null; unlocked: boolean }[];
  /** How the pictures are laid out; `images` are places in the list. Every picture is in one group, many alone. */
  groups: { title: string | null; images: number[] }[];
  endings: { title: string | null; reached: boolean }[];
  /** The music the player has heard. */
  music: Piece[];
  /** How many pieces there are. */
  music_count: number;
}

/** An entry of the glossary, in the player's language. */
export interface GlossaryEntry {
  /** What a run's `term` calls it. */
  key: string;
  title: string;
  /** None while it is still to be written. */
  paragraphs: TextRun[][];
}

export interface Glossary {
  /** Those the player has met, by title. */
  entries: GlossaryEntry[];
  /** How many there are. */
  count: number;
}

/** A record of a collection, by field. */
export type ContentRecord = { [field: string]: Json };

/** A piece of the music room. */
export interface Piece {
  key: string;
  title: string;
  composer: string | null;
}

export interface SaveInfo {
  slot: string;
  timestamp_ms: number;
  scene_title: string;
  label_title: string | null;
  summary: string;
  /** The stage when it was made; anything after an update of the engine. */
  stage: unknown;
  /** What the player wrote about it. */
  note: string;
  /** It can be neither replaced nor deleted. */
  locked: boolean;
}

/** What came of reading in a file of saves. All but `added` changed nothing. */
export type Import =
  | { result: "added"; added: number; /** The device had these already. */ known: number }
  | { result: "damaged" }
  | { result: "foreign"; /** The game it is from. */ title: string }
  | { result: "newer" }
  | { result: "no_slots"; free: number; needed: number }
  | { result: "full" };

/** What Studio asks for, as the host event `kuroko.command`. */
export type RemoteCommand =
  | { op: "start" }
  | { op: "advance" }
  | { op: "choose"; index: number }
  | { op: "rollback"; steps: number }
  | { op: "jump"; anchor: Json }
  | { op: "reload"; bundle: Json }
  | { op: "set"; name: string; value: Json };

/** The host event Studio sends its commands as. */
export const COMMAND_EVENT = "kuroko.command";
/** The host function the player posts its reports to. */
export const REPORT_EVENT = "kuroko.report";

/** `KurokoSession` of `kuroko/runtime`, with the types of its JSON. */
export interface Session {
  readonly game: GameInfo;
  /** The current beat in the player's languages, as after a change of them. */
  readonly view: View;
  /**
   * The address of a file: a `file:` URL, with `#` and a name in an archive; on the web a part of an address, from
   * the game's folder on.
   */
  address(path: string): string;
  /** The file of the asset that scripts call `key`, from the game's folder on; `null` where the game has none. */
  asset(kind: string, key: string): string | null;
  /** The records of a collection in the player's language; an asset in one is `{ key, file }`. */
  records(collection: string): ContentRecord[];
  /** The content of a file. Not on the web. */
  packed(path: string): Uint8Array<ArrayBuffer>;
  /** Copies the packs beside the program to where an update of the program leaves them. */
  keepPacks(): Promise<void>;
  /** Tells the story in the first of these languages the game has, for a player who has not chosen one. */
  greet(languages: string[]): void;
  title(): AudioCommand[];
  start(): Step;
  advance(): Step;
  /** `instant` where the player may pass; else as `advance`. */
  skipAhead(): Step;
  choose(index: number): Step;
  resumeCall(id: number, value: unknown): Step;
  rollback(steps: number): Step;
  /** On to the next menu, call, ending or unread line. */
  nextChoice(): Step;
  /** Back to the last menu; `null` where the way back does not reach one. */
  previousChoice(): Step | null;
  remote(command: unknown): Step | null;
  report(): Json;
  nextFrame(): Frame | null;
  nextCue(): Frame | null;
  finishBeat(): void;
  interrupt(): Click;
  voiceEnd(): Promise<void>;
  /** How far the mouths of the characters whose voices play on this device are open, from 0 to 1, by their ids. */
  mouths(): Record<string, number>;
  replayVoice(voice: Voice): AudioCommand[];
  /** Plays a piece in the place of the usual music, or gives that back. */
  playMusic(key: string | null): AudioCommand[];
  interfaceSound(of: InterfaceSound): AudioCommand[];
  audioConfig(): AudioBusConfig;
  preferences(): Preferences;
  setPreferences(preferences: Preferences): void;
  backlog(): BacklogEntry[];
  /** `null` in a game without one. */
  storyMap(): StoryMap | null;
  /** Goes back to the last visit to a part of the map, by its `id`, as if a save made there was loaded. */
  revisit(part: string): Step;
  gallery(): Gallery;
  /** Reads a scene of the gallery again, by its place there. The story waits, and nothing of it is kept. */
  replay(replay: number): Step;
  /** Goes back to where the story waits; `null` when that is the title screen: then call `title`. */
  endReplay(): Step | null;
  /** A scene is being read again. */
  readonly replaying: boolean;
  glossary(): Glossary;
  term(key: string): GlossaryEntry;
  upcoming(): string[];
  variables(): { [name: string]: Json };
  mockReturn(target: string): Json;
  /** Makes a font file of the game known to this device's text; the name of its family. Not on the web. */
  registerFont(file: string): Promise<string>;
  /** Whether the player's profile was whole; of a damaged one they keep what could be read. */
  restore(): Promise<boolean>;
  flush(): Promise<void>;
  /** What the slot then shows, or `null` when the device has no room for it. Not over a locked save. */
  save(slot: string): Promise<SaveInfo | null>;
  /**
   * The game saves the moment of this call by itself: what the slot then shows, or `null` with nothing new to save.
   * Fails without room.
   */
  autosave(): Promise<SaveInfo | null>;
  /** The slot the game saved in at the menu the player chose at last. */
  choiceSave(): Promise<string | null>;
  markSave(slot: string, mark: { note?: string; locked?: boolean }): Promise<SaveInfo>;
  /** Every save as the text of one file; `null` without any. */
  exportSaves(): Promise<string | null>;
  /** Takes the saves of a file into slots that are empty: their own, or else the first free of `slots`. */
  importSaves(text: string, slots: string[]): Promise<Import>;
  load(slot: string): Promise<Step>;
  saves(): Promise<SaveInfo[]>;
  /** Not a locked one. */
  deleteSave(slot: string): Promise<void>;
}
