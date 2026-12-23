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
  cast: { id: string; name: string; color: string }[];
  voiced: boolean;
  gallery: boolean;
  /** The URL of the folder with the assets; `null` on the web, where they lie next to the page. */
  root_url: string | null;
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
}

export interface MenuColors {
  background?: string;
  foreground?: string;
  card?: string;
  muted?: string;
  muted_foreground?: string;
  border?: string;
}

/** Pictures in place of the drawn boxes. */
export interface Boxes {
  dialogue?: BoxImage;
  nameplate?: BoxImage;
  choice?: BoxImage;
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
  camera: { zoom: number; x: number; y: number };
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
  /** From bottom to top; none means a placeholder. */
  layers: string[];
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
}

/** How one change of the stage is animated. */
export type StageCue =
  | { cue: "backdrop"; transition: string; /** The picture a `rule` follows. */ mask?: string; duration_ms: number }
  | { cue: "enter"; character: string; animation: string; duration_ms: number }
  | { cue: "exit"; character: CharacterSnapshot; animation: string; duration_ms: number }
  | { cue: "move"; character: string; duration_ms: number; ease: string }
  | { cue: "camera"; duration_ms: number }
  | { cue: "shake"; intensity: number; duration_ms: number }
  | { cue: "effect"; name: string; duration_ms: number }
  | { cue: "burst"; name: string; intensity: number; duration_ms: number };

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
}

/** Something between two characters; `at` counts Unicode scalar values. */
export type TextMark = { at: number } & ({ kind: "pause"; ms: number | null } | { kind: "cue" });

export interface Voice {
  key: string;
  path: string | null;
  character: string | null;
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
  /** The story goes on by itself once the line is shown. */
  auto_advance: boolean;
}

export interface OptionView extends Said {
  /** Its position in the script: what `choose` takes. */
  index: number;
  enabled: boolean;
  /** Why it is not. */
  hint: string | null;
}

export interface ChoiceBeat {
  type: "choice";
  prompt: PageLine | null;
  options: OptionView[];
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
  mode: "adv" | "nvl";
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
}

export type Click = { type: "snapped"; frame: Frame } | { type: "settled" } | { type: "locked" };

// Menus

export interface BacklogEntry extends Said {
  /** How many beats back it is. */
  steps: number;
  speaker: Speaker | null;
  voice: Voice | null;
}

export interface Gallery {
  images: { key: string; description: string | null; path: string | null; unlocked: boolean }[];
  endings: { title: string | null; reached: boolean }[];
}

export interface SaveInfo {
  slot: string;
  timestamp_ms: number;
  scene_title: string;
  label_title: string | null;
  summary: string;
  /** The stage when it was made; anything after an update of the engine. */
  stage: unknown;
}

/** What Studio asks for, as the host event `kuroko.command`. */
export type RemoteCommand =
  | { op: "start" }
  | { op: "advance" }
  | { op: "choose"; index: number }
  | { op: "rollback"; steps: number }
  | { op: "jump"; anchor: Json }
  | { op: "reload"; bundle: Json };

/** The host event Studio sends its commands as. */
export const COMMAND_EVENT = "kuroko.command";
/** The host function the player posts its reports to. */
export const REPORT_EVENT = "kuroko.report";

/** `KurokoSession` of `kuroko/runtime`, with the types of its JSON. */
export interface Session {
  readonly game: GameInfo;
  /** The current beat in the player's languages, as after a change of them. */
  readonly view: View;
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
  remote(command: unknown): Step | null;
  report(): Json;
  nextFrame(): Frame | null;
  nextCue(): Frame | null;
  finishBeat(): void;
  interrupt(): Click;
  voiceEnd(): Promise<void>;
  replayVoice(voice: Voice): AudioCommand[];
  audioConfig(): AudioBusConfig;
  preferences(): Preferences;
  setPreferences(preferences: Preferences): void;
  backlog(): BacklogEntry[];
  gallery(): Gallery;
  upcoming(): string[];
  variables(): { [name: string]: Json };
  mockReturn(target: string): Json;
  /** Makes a font file of the game known to this device's text; the name of its family. Not on the web. */
  registerFont(file: string): Promise<string>;
  /** Whether the player's profile was whole; of a damaged one they keep what could be read. */
  restore(): Promise<boolean>;
  flush(): Promise<void>;
  /** What the slot then shows, or `null` when the device has no room for it. */
  save(slot: string): Promise<SaveInfo | null>;
  load(slot: string): Promise<Step>;
  saves(): Promise<SaveInfo[]>;
  deleteSave(slot: string): Promise<void>;
}
