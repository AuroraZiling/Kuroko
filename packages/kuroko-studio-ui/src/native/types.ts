// The JSON of `kuroko-studio`: the Rust types of the same names, field by
// field. Lines and columns count from 0, columns in UTF-16 units.

import type { Boxes, FitMode, InterfaceSound, Json, Keyframes, MenuColors, ThemeInfo } from "kuroko-player-ui";

export type { Json, ThemeInfo };

export interface Position {
  line: number;
  column: number;
}

export interface Range {
  start: Position;
  end: Position;
}

// `snapshot.rs`

export interface Snapshot {
  folder: string;
  /** Why the files as they are now are no game; the rest is then from before. */
  broken: string | null;
  manifest: Manifest;
  theme: GameTheme;
  /** The theme with every value filled in. */
  look: ThemeInfo;
  characters: CharacterCard[];
  scenes: SceneInfo[];
  lore: LorePage[];
  glossary: GlossaryPage[];
  /** The directives the game brings itself. */
  directives: OwnDirective[];
  /** The screens and functions that its scripts can call. */
  calls: OwnCall[];
  /** The content of those screens, by name. */
  collections: Collection[];
  /** How people, props and the camera move by themselves, by name. */
  animations: { [name: string]: Keyframes };
  assets: AssetFile[];
  /** Where the pictures that were replaced are read from. */
  copies: { [file: string]: string };
  unresolved: MissingAsset[];
  problems: Problem[];
  unsaved: string[];
  conflicts: string[];
  /** The lines of the scenes that read or change each variable, counted from 0. */
  uses: { [variable: string]: { file: string; line: number }[] };
  custom_ui: boolean;
  /** The files of `ui/` that take the place of a part of the player. Studio shows the player's own. */
  ui_parts: { [part in "title" | "dialogue" | "choices" | "menu" | "hud" | "bubble" | "chat"]?: string };
}

/** How a game that is not open looks: `cover.rs`. */
export interface GameCover {
  /** The file of its picture. */
  picture: string | null;
  look: ThemeInfo;
}

export type VariableType = "bool" | "int" | "float" | "string" | "list";

export interface VariableDecl {
  type: VariableType;
  default: Json;
}

export interface Manifest {
  id: string;
  title: string;
  version: string;
  /** The picture of the game's program. */
  icon?: string;
  entry_scene: string;
  entry_label: string;
  stage: { width: number; height: number; fit_mode: FitMode };
  variables: { [name: string]: VariableDecl };
  persistent_variables: { [name: string]: VariableDecl };
  /** The map of the story in the players' menu. */
  flowchart?: FlowchartView | Flowchart;
  /** The scenes that the gallery plays again. */
  replays?: Replay[];
  /** How the gallery shows its pictures. */
  gallery?: { groups?: CgGroup[] };
  /** What the music room says about the music, by key. */
  music?: { [key: string]: MusicInfo };
  /** What an export makes of the files. */
  export?: { keep?: string[]; webp?: boolean; pack?: boolean };
}

/** Event pictures that share a place in the gallery, by key, in the order they are looked at. */
export interface CgGroup {
  title?: string;
  cgs: string[];
}

export interface MusicInfo {
  title?: string;
  composer?: string;
  /** Smaller numbers come first, and pieces without one last. */
  order?: number;
  hidden?: boolean;
}

export type FlowchartView = "off" | "visited" | "full";

export interface Flowchart {
  show: FlowchartView;
  /** The labels it leaves out, as `scene#label`. */
  hidden?: string[];
}

export interface Replay {
  title: string;
  scene: string;
  first: string;
  last?: string;
  /** What the variables are as it starts, where that is not what a new game has. */
  variables?: { [name: string]: Json };
}

export type HudPosition = "top-left" | "top-right" | "bottom-left" | "bottom-right";

export interface HudItem {
  label: string;
  expr: string;
}

export interface GameTheme {
  preset?: string;
  tokens: {
    accent?: string;
    dialogue_bg?: string;
    dialogue_text?: string;
    nameplate_bg?: string;
    radius_px?: number;
    backdrop_blur_px?: number;
    read_text?: string;
    title_text?: string;
    choice_bg?: string;
    choice_text?: string;
  };
  typography: {
    font_family?: string;
    title_font_family?: string;
    title_font_size?: number;
    dialogue_font_size?: number;
    line_height?: number;
    reader_fonts?: string[];
    shadow?: NonNullable<ThemeInfo["shadow"]>;
    glow?: NonNullable<ThemeInfo["glow"]>;
    outline?: NonNullable<ThemeInfo["outline"]>;
    fonts?: { [name: string]: string };
  };
  menu?: MenuColors;
  dialogue?: {
    position?: ThemeInfo["dialogue_position"];
    width_px?: number;
    lines?: number;
    face?: { side?: ThemeInfo["face_side"]; size_px?: number };
  };
  boxes?: Boxes;
  /** The keys of the sounds. */
  sounds?: Partial<Record<InterfaceSound, string>>;
  hud: { enabled: boolean; position: HudPosition; items: HudItem[] };
}

/** What an expression is drawn with; `null` is the `layers` of the card. */
export type ExpressionSource = null | string | { layers: CardLayer[] } | { placeholder: string };

/** A picture that lies over others, as a card has it: a path alone where that is all. */
export type CardLayer = string | PlacedLayer;

export interface PlacedLayer {
  /** With `{expression}`, `{outfit}` and `{pose}` in it where it has a picture for each. */
  image: string;
  /** Where its left and its top are on the lowest one, in pixels of that. */
  offset?: [number, number];
  /** How somebody has to look for it to be there. */
  when?: { [what in Naming]?: string | string[] };
}

/** What the names of a card are for. */
export type Naming = "expression" | "outfit" | "pose";

/** What reading a PSD file did. */
export interface Drawn {
  character: string;
  new: boolean;
  files: string[];
  expressions: string[];
  outfits?: string[];
  poses?: string[];
  /** Names of the card that the file no longer has. */
  gone?: string[];
  /** Layers of the card that are not from the file. */
  others?: string[];
  /** What of the file is not in the game, and why. */
  left_out?: string[];
}

/** A square of a sprite: its middle and its size, as parts of the picture. */
export interface FaceCut {
  x: number;
  y: number;
  size: number;
}

export interface CharacterCard {
  id: string;
  name: string;
  aliases: string[];
  theme_color: string;
  voice_gain: number;
  facing: "left" | "right";
  anchor: [number, number];
  default_scale: number;
  profile: string;
  /** What they can wear, and how they can stand: the first of each is how they come on. */
  outfits?: string[];
  poses?: string[];
  /** What lies over each other where an expression has no picture of its own, from the bottom up. */
  layers?: CardLayer[];
  /** What they are played with instead of pictures. */
  model?: ModelCard;
  /** The file they were drawn in. */
  psd?: { file: string; names?: { [name: string]: string } };
  expressions: { [key: string]: ExpressionSource };
  /** The face beside what they say: a path with `{expression}` in it, or a part of the sprite. */
  face?: string | FaceCut;
  /** Where on their picture a speech bubble points, from its top left corner. */
  bubble_anchor?: [number, number];
  /** Every line of theirs is to have a voice. */
  voiced?: boolean;
  file: string;
  /** What each expression is drawn with, in the first outfit and the first pose. */
  sprites: { [key: string]: Sprite };
}

/** A model, and what it does when. */
export interface ModelCard {
  file: string;
  /** The motion it goes on with. */
  idle?: string;
  expressions?: { [name: string]: ModelLook };
  poses?: { [name: string]: ModelLook };
  outfits?: { [name: string]: ModelLook };
  /** What opens its mouth and closes its eyes, where the card says. */
  mouth?: ModelSlide[];
  blink?: ModelSlide[];
}

/** What it does for a look: the name of a motion where that is all. */
export type ModelLook = string | { motion?: string; end?: MotionEnd; parameters?: { [name: string]: number }; skin?: string };
export type MotionEnd = "rest" | "stay" | "repeat";
export type ModelSlide = string | { parameter: string; from?: number; to?: number };

/** The model of a character, as `kuroko-tools` describes it. */
export interface Described {
  character: string;
  file: string;
  /** What it was made with. */
  kind: string | null;
  /** Every player shows it. */
  everywhere: boolean;
  /** `null` where this Studio cannot read it. */
  has: ModelContent | null;
  /** Why it cannot be shown. */
  problem: string | null;
}

export interface ModelContent {
  motions: { name: string; seconds: number }[];
  expressions: string[];
  parameters: { name: string; least: number; usual: number; most: number }[];
  skins: string[];
  mouth: string[];
  blink: string[];
}

/** The files of an expression. */
export interface Sprite {
  layers: string[];
  offsets: ([number, number] | null)[];
  missing: string[];
  description: string | null;
}

export interface LabelInfo {
  id: string;
  title: string | null;
  line: number;
  beats: number;
  endings: string[];
  reachable: boolean;
  dead_end: boolean;
}

export interface SceneInfo {
  id: string;
  title: string;
  file: string;
  /** The story starts here. */
  entry: boolean;
  beats: number;
  labels: LabelInfo[];
}

// `flow.rs`

/** The story map. */
export interface Flow {
  parts: Part[];
  ways: Way[];
  /** What was moved by hand, by `Part.id`: the left and top edge. */
  moved: { [part: string]: [number, number] };
  /** How wide and high a card is. */
  card: [number, number];
}

/** A label, as a card of the story map. */
export interface Part {
  id: string;
  title: string;
  /** The title of its scene. */
  scene: string;
  file: string;
  line: number;
  beats: number;
  /** How many parts it stands for: all of a scene that is one card, whose `id` is that of the scene. 0 for a label. */
  folds: number;
  /** What is behind everyone as it begins. */
  picture: Picture | null;
  /** The first thing that is said. */
  said: Opening | null;
  endings: string[];
  entry: boolean;
  reachable: boolean;
  dead_end: boolean;
  x: number;
  y: number;
}

/** What is behind everyone. */
export interface Picture {
  kind: "bg" | "cg";
  key: string;
  /** `null` while it is still to be made. */
  file: string | null;
  /** What it should show. */
  description: string | null;
}

/** The line a part begins with. */
export interface Opening {
  /** The name of who says it; `null` where nobody speaks. */
  name: string | null;
  words: string;
}

/** A way from one part to another. */
export interface Way {
  /** An index of `Flow.parts`. */
  from: number;
  /** `null` when the script has no such label. */
  to: number | null;
  target: string;
  kind: "jump" | "choice" | "fallthrough" | "call";
  option: string | null;
  conditions: string[];
  /** What the option sets: `trust += 1`. */
  effects: string[];
  line: number;
  /** The middle of each column it passes. */
  over: [number, number][];
}

export interface LorePage {
  file: string;
  title: string;
  tags: string[];
  /** How it begins. */
  excerpt: string;
}

/** An entry of the glossary. */
export interface GlossaryPage {
  /** What `{term:…}` calls it. */
  key: string;
  file: string;
  title: string;
  excerpt: string;
}

/** A directive that a game puts together from others, in its `directives.yaml`. */
export interface OwnDirective {
  name: string;
  description: string;
  /** What each of its values is where a script leaves it out; `null` for one it has to give. */
  params: { [name: string]: string | null };
  lines: string[];
  example: string;
  /** How its values are asked for, in the order that is said. One without is any text. */
  fields: [param: string, hint: FieldHint][];
}

/** What a value of the game's own is: `fields.rs`. */
export type FieldType = VariableType | "asset" | "character" | "label" | "ref";

/** The controls that a game can choose for a value. */
export type Control =
  | "text"
  | "multiline"
  | "number"
  | "slider"
  | "switch"
  | "select"
  | "multi-select"
  | "color"
  | "image"
  | "audio"
  | "character"
  | "label"
  | "variable";

/** How a value is asked for. It changes nothing of what the value is. */
export interface FieldHint {
  label?: string;
  help?: string;
  control?: Control;
  /** Of which kind a picture or a sound is. */
  kind?: AssetKind;
  options?: { value: Json; label?: string }[];
  min?: number;
  max?: number;
  step?: number;
  /** It is needed now and then only. */
  advanced?: boolean;
}

/** An argument of a `@call`. */
export interface OwnArg {
  name: string;
  type: FieldType;
  kind?: AssetKind;
  /** Whose id a `ref` is. */
  collection?: string;
  /** What each of a list is. */
  items?: ItemSpec;
  optional: boolean;
  editor?: FieldHint;
}

/** What each value of a list is. */
export interface ItemSpec {
  type: FieldType;
  kind?: AssetKind;
  collection?: string;
}

/** What a `@call` can lead to in the game's own TSX, as its files declare it. */
export interface OwnCall {
  target: string;
  kind: "ui" | "logic";
  name: string | null;
  description: string | null;
  module: string;
  /** The file that says so. */
  declared: string;
  args: OwnArg[];
  returns: VariableType | null;
  /** The collections that its screen shows. */
  reads: string[];
  /** What it can be tried with, the usual first. */
  results: Answer[];
}

/** One of the things that a call can answer. */
export interface Answer {
  value: Json;
  /** What writers know it by; without one it is called by its value. */
  name: string | null;
}

/** One thing that every record of a collection has. */
export interface RecordField {
  name: string;
  type: FieldType;
  kind?: AssetKind;
  collection?: string;
  items?: ItemSpec;
  optional?: boolean;
  /** Players read it, each in their language. */
  localized?: boolean;
  multiline?: boolean;
  editor?: FieldHint;
}

/** One thing of a collection. */
export interface ContentRecord {
  /** What scripts, translations and other records call it. */
  id: string;
  /** What people know it by. */
  title: string;
  file: string;
  order?: number;
  values: { [field: string]: Json };
  /** How many places name it. */
  uses: number;
}

/** The content of a screen of the game, as its files declare it, with its records in their order. */
export interface Collection {
  name: string;
  title: string | null;
  description: string | null;
  /** The call that declares it. */
  call: string;
  declared: string;
  display: { title?: string; thumbnail?: string };
  fields: RecordField[];
  records: ContentRecord[];
  /** The files that cannot be read. */
  damaged: string[];
}

/** Every place that has to do with a record: `StudioProject.recordUses`. */
export interface RecordUses {
  /** Those that name it. */
  places: RecordUse[];
  /** Those that can come to any of its collection. */
  whole: RecordUse[];
}

export interface RecordUse {
  /** By its name as something that is given, or as what an answer is compared with; `null` where any can be meant. */
  by: "word" | "result" | null;
  file: string;
  /** Counted from 0. */
  line: number;
  words: string;
}

export type AssetKind =
  | "bg"
  | "cg"
  | "mask"
  | "sprite"
  | "face"
  | "model"
  | "prop"
  | "bgm"
  | "bgs"
  | "se"
  | "voice"
  | "video"
  | "font"
  | "ui"
  | "effect"
  | "transition"
  | "particle";

export interface AssetFile {
  file: string;
  kind: AssetKind | null;
  key: string;
  /** How often each file of the game comes to it; the player itself is under no name. */
  uses: { [file: string]: number };
}

/** The places that come to an asset: `uses.rs`. */
export interface AssetUses {
  files: string[];
  places: AssetPlace[];
  /** The game has screens of its own, which may show it without saying so. */
  unsure: boolean;
}

export interface AssetPlace {
  /** What the place asks for: a background is found for an event picture too. */
  kind: AssetKind;
  key: string;
  /**
   * How it comes to the file: its name is written there, or one with variables in it; a line finds its voice by the id it
   * has; the player looks for it by itself.
   */
  by: "word" | "pattern" | "line" | "player";
  file: string | null;
  /** Counted from 0. */
  line: number;
  /** What the line says. */
  words: string;
}

export interface MissingAsset {
  kind: AssetKind;
  key: string;
  description: string | null;
  /** Where its file is looked for. */
  expected: string[];
  uses: number;
  /** The same, by the files of the game that ask for it. */
  places: { [file: string]: number };
  file: string | null;
  line: number;
}

export interface Problem {
  code: string;
  severity: "error" | "warning";
  message: string;
  help: string | null;
  file: string;
  range: Range;
}

// `workspace.rs`

export interface Changes {
  files: string[];
  conflicts: string[];
  /** Files came or went. */
  listing: boolean;
}

export interface Saved {
  saved: string[];
  conflicts: string[];
  errors: string[];
}

// `workspace/versions.rs`

/** One of two versions of a file. */
export interface Version {
  state: "gone" | "text" | "unreadable" | "media";
  /** Where it can be read, in the game's folder; unsaved edits are nowhere. */
  path: string | null;
  text: string | null;
  /** The first line that is no text, from 1. */
  line: number | null;
  /** When it was written, in milliseconds. */
  at: number | null;
  size: number | null;
  wrong: {
    count: number;
    first: Finding | null;
    message: string;
    /** The files are no game with it. */
    breaks: boolean;
  } | null;
}

/** Some lines, each in three parts of which the middle one differs. The first has the number `line`, from 1. */
export interface Passage {
  line: number;
  lines: [string, string, string][];
}

export interface Change {
  before: Passage;
  after: Passage;
}

/** What is in the place of a file at the left, and the writer's version or one that was kept at the right. */
export interface Compared {
  file: string;
  /** What was looked at: whatever is decided is about this and nothing newer. */
  seen: string;
  left: Version;
  right: Version;
  /** The first of the places where they differ. */
  changes: Change[];
  /** How many there are. */
  count: number;
}

/** What came of a decision. */
export interface Outcome {
  /** There is a newer version, and nothing was done. */
  moved: boolean;
  /** Where the version that lost is. */
  kept: string | null;
}

/** A version in `.cache/recovered`. */
export interface Kept {
  name: string;
  file: string | null;
  kind: "text" | "picture" | "sound" | "video" | "other";
  at: number;
  size: number;
}

// `find.rs`

export type FoundKind = "scene" | "label" | "character" | "expression" | "asset" | "animation" | "variable" | "record" | "use" | "line" | "lore" | "glossary" | "text";

/** Something of the game, and where it is. */
export interface Found {
  kind: FoundKind;
  /** What the script calls it; for a use what it comes to, and for a translated text what that is known by. */
  key: string;
  /** What it is called, or who says it. */
  title: string;
  /** The text around what was looked for. */
  excerpt: string;
  file: string | null;
  at: Position;
  /** What a file is to the script. */
  asset?: AssetKind;
  /** How many places come to it. */
  uses?: number;
  /** The language of a translated text. */
  language?: string;
}

// `card.rs`

export type FieldKind =
  | { kind: "asset"; asset: AssetKind }
  | { kind: "choice" | "animation"; options: string[] }
  | { kind: "number"; min: number; max: number; step: number }
  /** Somebody or something on the stage, or the `camera` where it can be that. */
  | { kind: "subject"; camera: boolean }
  /** A value of a directive of the game's own, and what it is without one. */
  | { kind: "param"; usual: string | null }
  /** An argument of a call, where the script gives it: `literal` for a plain value, `variable` for nothing but one. */
  | { kind: "arg"; literal: Json | null; variable: string | null }
  | {
      kind:
        | "character"
        | "expression"
        | "outfit"
        | "pose"
        | "text"
        | "name"
        | "duration"
        | "flag"
        | "bool"
        | "placement"
        | "point"
        | "keyframes"
        | "tint"
        | "shake"
        | "variable"
        | "local"
        | "expr"
        | "label"
        | "call"
        | "args";
    };

/** One value of a directive, as the script writes it. */
export type Field = FieldKind & { key: string; value: string | null; required: boolean };

export interface Card {
  name: string;
  fields: Field[];
}

export interface DirectiveInfo {
  name: string;
  example: string;
  about: string;
  /** It stands in a row with its neighbors, and not on a line of its own. */
  row: boolean;
}

// `condition.rs`

/** A condition that is a list of comparisons. */
export interface Condition {
  /** One that holds is enough; otherwise all have to. */
  any: boolean;
  tests: Test[];
}

export interface Test {
  variable: string;
  op: "==" | "!=" | "<" | "<=" | ">" | ">=";
  /** A literal or another variable, as the script writes it. */
  value: string;
}

// `document.rs`

/** A node of the visual editor's document, as ProseMirror writes it. */
export interface DocNode {
  type: string;
  attrs?: { [name: string]: Json };
  content?: DocNode[];
  marks?: { type: string; attrs?: { [name: string]: Json } }[];
  text?: string;
}

/** A text that was written elsewhere, as lines of a scene: `StudioProject.manuscript`. */
export interface Manuscript {
  pieces: Piece[];
  /** Who seems to speak, in the order they do. */
  names: WrittenName[];
  /** Every line of it is a paragraph. */
  lines: boolean;
  /** The ids and labels that others have already. */
  taken: string[];
}

/** A block of script, or a paragraph as both things that it can be. */
export type Piece = { node: DocNode; part?: undefined } | { part: Paragraph; node?: undefined };

export interface Paragraph {
  id: string | null;
  line: number;
  /** As it was written. */
  text: string;
  /** All of it, as inline nodes. */
  plain: DocNode[];
  said: {
    /** Which of the names. */
    name: number;
    /** What is in brackets after the name. */
    note: string | null;
    attrs: { [name: string]: Json };
    words: DocNode[];
  } | null;
}

/** A name that somebody seems to speak under. */
export interface WrittenName {
  written: string;
  /** The ids of those it can mean: one is sure, and none is new. */
  who: string[];
  count: number;
  /** More than one colon says that it is a name. */
  likely: boolean;
  says: string;
}

/** Every place that has to do with a variable: `StudioProject.variableUses`. */
export interface VariableUses {
  places: VariableUse[];
  /** The other files that name it. */
  files: string[];
  /** The game has screens of its own, which may read it without saying so. */
  unsure: boolean;
}

export interface VariableUse {
  file: string;
  /** Counted from 0. */
  line: number;
  words: string;
  /** The line gives it a value, and does not only read it. */
  writes: boolean;
  /** Its name can be told there from the other words. */
  clear: boolean;
}

export interface Placed {
  doc: DocNode;
  /** Where each top-level node is written; `null` for one that is not written. */
  ranges: (Range | null)[];
  /** How deep each is inside conditions. */
  depths: number[];
}

// `complete.rs`

export interface CompletionItem {
  label: string;
  detail?: string;
  insertText?: string;
}

// `table.rs`, `recording.rs` and `stats.rs` of the project crate, `exchange.rs` and `voices.rs` of the tools

/** A language of the game. */
export interface GameLanguage {
  tag: string;
  /** What it calls itself. */
  name: string;
  /** The scripts are written in it. */
  own: boolean;
  /** Players can choose it. */
  offered: boolean;
  /** Its file cannot be read: nothing here has what is in it. */
  damaged: boolean;
  progress: { texts: number; missing: number; outdated: number };
  /** The lines that are to have a voice, and those that have one. */
  wanted: number;
  recorded: number;
}

export type TextState = "missing" | "outdated" | "done";

/** A text of the game with its translation. */
export interface TextRow {
  key: string;
  kind: "line" | "option" | "name" | "title" | "hud" | "hint" | "glossary" | "record" | "menu";
  scene?: string;
  file?: string;
  /** From 1. */
  line?: number;
  speaker?: string;
  source: string;
  text: string;
  /** What it was made from, where the game says something else now. */
  was?: string;
  state: TextState;
  problems?: string[];
}

/** What taking translations in did. */
export interface Taken {
  ok: boolean;
  changed: number;
  confirmed: number;
  unchanged: number;
  empty: number;
  outdated?: string[];
  unknown?: string[];
  problems?: { key: string; message: string }[];
}

/** A line somebody says into a microphone. */
export interface VoiceLine {
  id: string | null;
  scene: string;
  scene_title: string;
  file: string;
  /** From 1. */
  line: number;
  speaker: string | null;
  name: string | null;
  expression?: string;
  text: string;
  before?: string;
  wanted: boolean;
  key: string | null;
  clip?: string;
}

/** What one character says. */
export interface VoiceSheet {
  speaker: string | null;
  name: string;
  recorded: number;
  lines: VoiceLine[];
}

/** What taking recordings in did. */
export interface Takes {
  ok: boolean;
  taken: { [key: string]: string };
  earlier?: string[];
  unknown?: string[];
  missing: number;
  turned_on: boolean;
}

export interface Amount {
  lines: number;
  options: number;
  /** Words or characters. */
  count: number;
  minutes: number;
}

export type CountUnit = "words" | "characters";

export interface Stats extends Amount {
  language: string;
  unit: CountUnit;
  choices: number;
  endings: number;
  to_voice: number;
  voiced: number;
  scenes: (Amount & { scene: string; title: string; file: string; choices: number })[];
  speakers: (Amount & { speaker: string | null; name: string | null; voiced: number })[];
  languages: (Amount & { language: string; unit: CountUnit; voiced: number })[];
}

// `playtest.rs`

export interface Anchor {
  scene: string;
  label: string;
  ordinal: number;
  text_hash: string;
  beat_id?: string;
}

export type Said =
  | { event: "beat"; anchor: Anchor | null; exact: boolean; barred: boolean; by_hand: boolean }
  | { event: "ended"; ok: boolean; code: number | null; log: string[] };

/** What the exporter and the playtest say is wrong; lines and columns from 1. */
export interface Finding {
  code: string;
  severity: "error" | "warning";
  message: string;
  file: string;
  line: number;
  col: number;
  help?: string;
}

export interface ExportReport {
  ok: boolean;
  target: string;
  out: string;
  entry: string;
  files: number;
  bytes: number;
  diagnostics?: Finding[];
}
