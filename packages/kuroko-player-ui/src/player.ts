import { type Accessor, batch, computed, Image, type Signal, signal } from "nsh";
import { t } from "nsh/i18n";

import { openFile, saveFile } from "./files";
import { type KeyEntry, keysOf } from "./keys";
import { showPiece } from "./media";
import type { PadSource } from "./pad/source";
import { type CustomUi, NO_CUSTOM_UI, type Parts } from "./runtime/custom";
import type { PageName, TimeLeft } from "./runtime/game-ui";
import type {
  Beat,
  CallBeat,
  CharacterSnapshot,
  ChoiceBeat,
  ContentRecord,
  Frame,
  GameInfo,
  Glossary,
  GlossaryEntry,
  Import,
  InterfaceSound,
  Json,
  MapPart,
  Piece,
  Preferences,
  SaveInfo,
  Session,
  StageSnapshot,
  Step,
  StoryMap,
  View,
  Voice,
  ThemeInfo,
} from "./runtime/protocol";
import { spritesOf } from "./runtime/protocol";
import type { Sound } from "./runtime/sound";
import { filesOf } from "./stage/models";
import { SILENCE, type Speech } from "./stage/Sprite";
import type { StageState } from "./stage/StageRenderer";
import { graphemes, plain } from "./text";
import { motion } from "./theme";
import { Typewriter } from "./typewriter";
import { describe } from "./voicing/narrate";
import type { SpeechSource } from "./voicing/source";
import { Voicing } from "./voicing/voicing";

export type { PageName };

/** How long a line is there until its reading has begun. */
const VOICE_BEGINS_MS = 50;

/** How a beat starts: played, cut short by a click, or shown again as after a rollback. */
type Entrance = "play" | "click" | "restore";

/** Something to ask before it is done. */
export interface Question {
  title: string;
  message: string;
  /** What the button that does it says. */
  action: string;
  danger?: boolean;
  /** Has the player write something, too: what it is, what is there already, and the most characters it takes. */
  field?: { label: string; value: string; most: number };
  /** `text` is what they wrote. */
  run: (text: string) => void;
}

/** An entry of the glossary the player looks at. */
export interface Lookup {
  key: string;
  /** The entries that `next` and `previous` lead to: those of the line, or of the whole page. */
  among: readonly string[];
  /** The one whose text led here. */
  from: Lookup | null;
}

/** The time for a choice, in milliseconds. */
interface Clock {
  total: number;
  left: number;
  /** When it was last counted, on the clock of `performance.now()`. */
  at: number;
  /** The option that is taken at the end. */
  fallback: number;
}

export interface PlayerOptions {
  session: Session;
  sound: Sound;
  /** The URL of a project-relative file, for a view. */
  url: (path: string) => string;
  /** Its address for the stage on the graphics card, if that is another one. */
  file?: (path: string) => string;
  custom?: CustomUi;
  /** Loads an image ahead of showing it. */
  loadImage?: (url: string) => Promise<void>;
  /** Hears after each beat, as Studio does. */
  onBeat?: () => void;
  /** The controllers of the device. */
  pads?: PadSource;
  /** What can read aloud on the device. */
  speech?: SpeechSource;
  /** Ends the app, where an app ends itself. */
  quit?: () => void;
  /** The device's languages, best first: the story starts in the first the game has. */
  languages?: readonly string[];
  /** Hears which language the story is told in, with the game's words for the menus, once it is open and after each change. */
  onLanguage?: (language: string, menu: GameInfo["menu"]) => void;
}

export const QUICK_SLOT = "quick";
/** The slots the game itself saves in, each in its turn. */
export const AUTO_SLOTS: readonly string[] = ["auto-1", "auto-2", "auto-3"];
/** The slots the player saves in: pages of so many. */
export const PAGES = 8;
export const PAGE_SLOTS = 6;
const OWN_SLOTS = Array.from({ length: PAGES * PAGE_SLOTS }, (_, at) => String(at + 1));
/** The most characters of a note on a save. */
const NOTE = 80;

/** How long an ending stands before a press leaves it: a reader in a hurry must not miss it. */
const ENDING_MS = 1500;
/** Between two beats while the player skips. */
const SKIP_MS = 50;
/** How long a transition waits for its pictures before it starts without them. */
const PICTURES_MS = 1500;
/** How long a video without a file stands in for itself. */
const MISSING_VIDEO_MS = 2000;
/** Reading speed where text shows at once, in characters per second. */
const READING_SPEED = 25;
/** How soon the profile is kept after it changed. */
const FLUSH_MS = 2000;
/** How often the time for a choice is counted. */
const CLOCK_MS = 100;
/** How often a mouth follows its voice. */
const MOUTH_MS = 50;
/** After another sound of the interface, coming to a control makes none: the focus moves by itself then. */
const QUIET_MS = 150;
/** Of what happens at once, the later here is heard. */
const SOUNDS: readonly InterfaceSound[] = ["move", "press", "close", "open"];
const IMAGE = /\.(png|jpe?g|webp|avif|gif|svg)$/i;
const MODEL = /\.(in[px]|model3\.json|skel|json)$/i;

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

/**
 * One player at one game: plays the runtime's steps in time and takes the player's commands. It decides nothing about
 * the story. Every step has a turn; what a turn still had to do is dropped once a new one starts.
 */
export class Player {
  readonly url: (path: string) => string;
  readonly file: (path: string) => string;
  readonly custom: CustomUi;
  readonly pads: PadSource | null;
  /** Reads aloud to who wants it. */
  readonly voicing: Voicing;
  /** Ends the app: offered to who has a controller in their hands, and no window to close. */
  readonly quit: (() => void) | null;
  readonly #session: Session;
  readonly #sound: Sound;
  /** Loads a picture for the stage on the graphics card, while that draws. */
  #ahead: ((file: string) => Promise<void>) | null = null;
  readonly #prefetch: (url: string) => Promise<void>;
  /** When the ending was reached, on the clock of `performance.now()`. */
  #endedAt = 0;
  readonly #onBeat: () => void;
  readonly #languages: readonly string[];
  readonly #onLanguage: (language: string, menu: GameInfo["menu"]) => void;

  readonly #game: Signal<GameInfo>;
  /** The collections that a screen asked for, as long as the game is this one. */
  #records: { of: GameInfo | null; by: Map<string, ContentRecord[]> } = { of: null, by: new Map() };
  readonly #dress = signal<ThemeInfo | null>(null);
  /** The game as it is shown. */
  readonly #shown: Accessor<GameInfo>;
  readonly #preferences: Signal<Preferences>;
  readonly #screen = signal<"title" | "story">("title");
  readonly #page = signal<PageName | null>(null);
  readonly #controller = signal(false);
  readonly #stage = signal<StageState | null>(null);
  readonly #view = signal<View | null>(null);
  readonly #line = signal<Typewriter | null>(null);
  readonly #staging = signal(false);
  readonly #finished = signal(false);
  readonly #hidden = signal(false);
  readonly #auto = signal(false);
  readonly #skipping = signal(false);
  readonly #saves = signal<ReadonlyMap<string, SaveInfo>>(new Map());
  readonly #notice = signal<{ id: number; text: string } | null>(null);
  readonly #question = signal<Question | null>(null);
  readonly #lookup = signal<Lookup | null>(null);
  readonly #replaying = signal(false);
  readonly #music = signal<Piece | null>(null);
  readonly #time = signal<TimeLeft | null>(null);
  /** How far the mouths of those are open whose voices play. */
  readonly #mouths = signal<Speech["mouths"]>(SILENCE.mouths);
  readonly #speech = computed((): Speech => {
    const mouths = this.#mouths();
    const beat = this.#view()?.beat;
    const mute = beat?.type === "line" && (beat.voice?.path ?? null) === null;
    const talking = mute && this.#line()?.state() === "typing" ? (beat.speaker?.id ?? null) : null;
    return talking === null && mouths === SILENCE.mouths ? SILENCE : { mouths, talking };
  });
  readonly #fallback = signal<number | null>(null);
  readonly #reading = computed(() => {
    const beat = this.#view()?.beat.type;
    return beat === "line" || beat === "wait" || beat === "video";
  });
  readonly #pages: Accessor<PageName[]>;
  /** The tab that a page of the menu was left at. */
  readonly tabs = new Map<PageName, string>();

  #turn = 0;
  /** The step being played; `view` follows once its staging is over. */
  #step: Step | null = null;
  /** Whether the step's beat has started, its staging over. */
  #entered = false;
  /** Whether the player knows that their profile is not kept, and that the game does not save by itself. */
  #told = false;
  #toldSaves = false;
  /** Skipping lasts as long as the key for it is held. */
  #held = false;
  /** The menu that skipping stopped at. */
  #skippedTo: Step | null = null;
  /** Of each line of a full-screen page, whether the player had read it when it came; and of the last line anywhere. */
  #readOnPage: boolean[] = [];
  #readLast = true;
  readonly #reels = new Set<() => boolean>();
  /** The sound to make once what is happening now is over. */
  #sounding: InterfaceSound | null = null;
  #soundedAt = 0;
  #loaded = new Set<string>();
  #closed: (() => void)[] = [];
  #flushTimer: number | undefined;
  #skipTimer: number | undefined;
  #clock: Clock | null = null;
  #clockTimer: number | undefined;
  #mouthTimer: number | undefined;
  #away = false;

  constructor(options: PlayerOptions) {
    this.url = options.url;
    this.file = options.file ?? options.url;
    this.custom = options.custom ?? NO_CUSTOM_UI;
    this.pads = options.pads ?? null;
    this.quit = options.quit ?? null;
    this.#session = options.session;
    this.#sound = options.sound;
    this.#prefetch = options.loadImage ?? ((url) => Image.prefetch(url));
    this.#onBeat = options.onBeat ?? (() => {});
    this.#languages = options.languages ?? [];
    this.#onLanguage = options.onLanguage ?? (() => {});
    this.#game = signal(options.session.game);
    this.#shown = computed(() => {
      const [game, theme] = [this.#game(), this.#dress()];
      return theme === null ? game : { ...game, theme };
    });
    this.#preferences = signal(options.session.preferences());
    this.voicing = new Voicing(options.speech ?? null, this.#preferences);
    this.#pages = computed((): PageName[] => {
      const { gallery, flowchart, glossary } = this.#game();
      const known = glossary ? (["glossary"] as const) : [];
      if (this.#replaying()) return ["backlog", "settings", ...known];
      return [
        ...(this.#screen() === "story" ? (["save", "load", "backlog"] as const) : (["load"] as const)),
        "settings",
        ...(gallery ? (["gallery"] as const) : []),
        ...(flowchart ? (["map"] as const) : []),
        ...known,
      ];
    });
  }

  // What the screens show

  get game(): Accessor<GameInfo> {
    return this.#shown;
  }
  /** Shows the game in another look, for whoever is making one; `null` for its own. */
  dress(theme: ThemeInfo | null): void {
    this.#dress.set(theme);
  }
  /** Who speaks now, for the mouths on the stage. */
  get speech(): Accessor<Speech> {
    return this.#speech;
  }
  get screen(): Accessor<"title" | "story"> {
    return this.#screen;
  }
  /** Whether a controller was used since the player opened. */
  get controller(): Accessor<boolean> {
    return this.#controller;
  }
  /** The menu page over the screen. */
  get page(): Accessor<PageName | null> {
    return this.#page;
  }
  get stage(): Accessor<StageState | null> {
    return this.#stage;
  }
  get view(): Accessor<View | null> {
    return this.#view;
  }
  /** The current line's typewriter. */
  get line(): Accessor<Typewriter | null> {
    return this.#line;
  }
  /** Staging runs before the next beat: there is nothing to read. */
  get staging(): Accessor<boolean> {
    return this.#staging;
  }
  /** The line is shown and waits for the player. */
  get finished(): Accessor<boolean> {
    return this.#finished;
  }
  /** The player hid the interface. */
  get hidden(): Accessor<boolean> {
    return this.#hidden;
  }
  get auto(): Accessor<boolean> {
    return this.#auto;
  }
  get skipping(): Accessor<boolean> {
    return this.#skipping;
  }
  get saves(): Accessor<ReadonlyMap<string, SaveInfo>> {
    return this.#saves;
  }
  get preferences(): Accessor<Preferences> {
    return this.#preferences;
  }
  /** Copies what the player put beside the game to where an update leaves it. False when that did not go well. */
  async keepPacks(): Promise<boolean> {
    try {
      await this.#session.keepPacks();
      return true;
    } catch (error) {
      this.#say(t("notice.notUpdated", { reason: message(error) }));
      return false;
    }
  }
  /** The latest short message to the player. */
  get notice(): Accessor<{ id: number; text: string } | null> {
    return this.#notice;
  }
  /** What the player is asked now. */
  get question(): Accessor<Question | null> {
    return this.#question;
  }
  /** The entry of the glossary that lies over everything else. */
  get lookup(): Accessor<Lookup | null> {
    return this.#lookup;
  }
  /** What is left of the time for the choice; `null` without a limit. */
  get time(): Accessor<TimeLeft | null> {
    return this.#time;
  }
  /** The option that is being taken, as the time is over. */
  get fallback(): Accessor<number | null> {
    return this.#fallback;
  }
  /** Something lies over the story: a page of the menu, a question or an entry of the glossary. */
  covered(): boolean {
    return this.#page() !== null || this.#question() !== null || this.#lookup() !== null;
  }
  /** The pages the menu has now. */
  get pages(): Accessor<PageName[]> {
    return this.#pages;
  }
  /** A scene of the gallery is being read again: the story waits, and nothing is saved. */
  get replaying(): Accessor<boolean> {
    return this.#replaying;
  }
  /** What the music room plays. */
  get music(): Accessor<Piece | null> {
    return this.#music;
  }
  /** The beat is one that the story goes on from by itself or at a press. */
  get reading(): Accessor<boolean> {
    return this.#reading;
  }
  /** Whether the player had read the current line before, or the one a menu answers. */
  read(): boolean {
    const view = this.#view();
    return view?.beat.type === "line" ? view.seen : this.#readLast;
  }
  /** The same of a line of the full-screen page. Of a page that was loaded, all but the last were. */
  readOnPage(index: number): boolean {
    this.#view();
    return this.#readOnPage[index] ?? true;
  }
  /** How much larger or smaller than the theme's the player has the story's text. */
  get textScale(): number {
    return this.#preferences().text_scale;
  }
  /** The font the player reads the story in, as `theme.json` names it; `null` for the theme's own. */
  get readerFont(): string | null {
    const { font } = this.#preferences();
    return font !== null && this.#game().theme.reader_fonts.includes(font) ? font : null;
  }
  /** Whether advancing cuts the voice off, by the player's choice or the game's. */
  get voiceInterrupt(): boolean {
    return this.#session.audioConfig().interrupt_voice;
  }
  get newestSave(): SaveInfo | null {
    const all = [...this.#saves().values()];
    return all.reduce<SaveInfo | null>(
      (newest, save) => (newest === null || save.timestamp_ms > newest.timestamp_ms ? save : newest),
      null,
    );
  }

  // Opening and closing

  /** Takes up the player's profile and saves, and shows the title screen. */
  async open(): Promise<void> {
    const whole = await this.#session.restore();
    this.#session.greet([...this.#languages]);
    this.#preferences.set(this.#session.preferences());
    this.#game.set(this.#session.game);
    this.#onLanguage(this.#game().language, this.#game().menu);
    this.#sound.configure(this.#session.audioConfig());
    await this.#loadSaves();
    if (this.#step === null) this.toTitle();
    const refused = this.#game().packs.find(({ problem }) => problem !== null);
    if (refused !== undefined) this.#say(t("notice.pack", { title: refused.title }));
    if (!whole) this.#say(t("notice.damaged"));
  }

  dispose(): void {
    clearInterval(this.#mouthTimer);
    this.#take();
    void this.leave();
    this.#endMusic();
    this.#sound.dispose();
  }

  /** Keeps what would be lost if the player did not come back. */
  async leave(): Promise<void> {
    await Promise.all([this.autosave(), this.flush()]);
  }

  toTitle(): void {
    // Whoever leaves the story finds their way back to where they were.
    if (this.#step !== null) void this.autosave();
    this.#take();
    this.#endMusic();
    batch(() => {
      this.#replaying.set(false);
      this.#screen.set("title");
      this.#page.set(null);
      this.#lookup.set(null);
      this.#stage.set(null);
      this.#view.set(null);
      this.#staging.set(false);
      this.#hidden.set(false);
      this.#auto.set(false);
    });
    this.#step = null;
    this.#sound.run(this.#session.title());
    this.#preload();
    void this.flush();
    this.#release();
  }

  // The story

  start(): void {
    this.#command(() => this.#session.start());
  }

  /** A press on the stage, Space or Enter. */
  press(): void {
    if (this.covered() || this.#step === null) return;
    if (this.#hidden()) {
      this.#hidden.set(false);
      return;
    }
    if (this.#skipping() || this.#auto()) {
      this.stopSkip();
      this.#auto.set(false);
      return;
    }
    const line = this.#entered ? this.#line() : null;
    if (line?.state() === "waiting") {
      line.resume();
      return;
    }
    const click = this.#session.interrupt();
    if (click.type === "locked") return;
    if (click.type === "snapped") {
      this.#snap(click.frame);
      return;
    }
    if (!this.#entered) return;
    if (this.#turnReel()) return;
    const { type } = this.#step.view.beat;
    if (type === "ended") {
      if (performance.now() - this.#endedAt > ENDING_MS) this.toTitle();
    } else if (type === "line" || type === "wait" || type === "video") this.#command(() => this.#session.advance());
  }

  /** The player has made up their mind: the time for the choice no longer counts. */
  decided(): void {
    clearTimeout(this.#clockTimer);
    this.#clock = null;
  }

  choose(index: number): void {
    if (this.#fallback() !== null && index !== this.#fallback()) return;
    const skipped = this.#skippedTo !== null && this.#skippedTo === this.#step;
    if (!this.#command(() => this.#session.choose(index))) return;
    const { skip_after_choice, skip_unread } = this.#preferences();
    if (!skipped || !skip_after_choice || !(this.#step?.view.seen || skip_unread)) return;
    this.#skipping.set(true);
    this.#skipTimer = setTimeout(() => this.#skip(), SKIP_MS);
  }

  /** Back to the last menu, to choose again. Too far back, the save made there leads to it. */
  async previousChoice(): Promise<void> {
    if (this.#step === null) return;
    this.stopSkip();
    this.#auto.set(false);
    let step: Step | null;
    try {
      step = this.#session.previousChoice();
    } catch (error) {
      this.#say(message(error));
      return;
    }
    if (step !== null) {
      this.#play(step);
      return;
    }
    const slot = await this.#session.choiceSave();
    if (slot === null) {
      this.#say(t("notice.noChoice"));
      return;
    }
    this.ask({
      title: t("ask.choiceTitle"),
      message: t("ask.choiceMessage"),
      action: t("page.load"),
      run: () => void this.load(slot),
    });
  }

  /** On to the next menu, or to what else wants the player: a screen, an ending, a line they have not read. */
  nextChoice(): void {
    const beat = this.#step?.view.beat.type;
    if (beat !== "line" && beat !== "wait" && beat !== "video") return;
    this.stopSkip();
    this.#auto.set(false);
    if (this.#command(() => this.#session.nextChoice())) this.#sayUnread();
  }

  /** The address of an asset by the name scripts have for it; `null` where the game has none. */
  asset(kind: string, key: string): string | null {
    const path = this.#session.asset(kind, key);
    return path === null ? null : this.url(path);
  }

  /** The records of a collection for a screen of the game's, in the language of the story. */
  records(collection: string): ContentRecord[] {
    // Only assets are objects.
    const shown = (value: Json): Json => {
      if (Array.isArray(value)) return value.map(shown);
      if (value === null || typeof value !== "object") return value;
      const { key, file } = value;
      return { key: key ?? "", src: typeof file === "string" ? this.url(file) : null };
    };
    // Another language, or an edited game, says them anew.
    const game = this.#game();
    if (this.#records.of !== game) this.#records = { of: game, by: new Map() };
    const known = this.#records.by.get(collection);
    if (known !== undefined) return known;
    const records = this.#session.records(collection);
    const read = records.map((record) => Object.freeze(Object.fromEntries(Object.entries(record).map(([field, value]) => [field, shown(value)]))));
    this.#records.by.set(collection, read);
    return read;
  }

  /** Ends the call `id`; a value the story does not take leaves it open. */
  complete(id: number, value?: Json): void {
    this.#command(() => this.#session.resumeCall(id, value ?? null));
  }

  /** The video of the current beat is over. */
  videoEnded(): void {
    if (this.#step?.view.beat.type !== "video") return;
    this.#session.finishBeat();
    this.#command(() => this.#session.advance());
  }

  rollback(steps = 1): void {
    if (this.#step === null || this.#step.view.rollback < 1) return;
    this.stopSkip();
    this.#auto.set(false);
    this.#command(() => this.#session.rollback(steps));
  }

  toggleHidden(): void {
    if (this.#screen() === "story" && this.#page() === null) this.#hidden.update((hidden) => !hidden);
  }

  /**
   * Has `turn` show more of a line that is too long for its room, before the story goes on. It gives whether there was
   * more to show. Returns what takes it away again.
   */
  addReel(turn: () => boolean): () => void {
    this.#reels.add(turn);
    return () => this.#reels.delete(turn);
  }

  #turnReel(): boolean {
    return [...this.#reels].filter((turn) => turn()).length > 0;
  }

  toggleAuto(): void {
    this.stopSkip();
    this.#auto.update((auto) => !auto);
    if (this.#finished()) void this.#advanceByItself(this.#turn);
  }

  /** Skips until something wants the player, or, `held`, until `releaseSkip`. */
  startSkip(held = false): void {
    if (this.#skipping() || this.#screen() !== "story" || this.#page() !== null) return;
    this.#held = held;
    batch(() => {
      this.#auto.set(false);
      this.#hidden.set(false);
      this.#skipping.set(true);
    });
    this.#skip();
  }

  toggleSkip(): void {
    if (this.#skipping()) this.stopSkip();
    else this.startSkip();
  }

  stopSkip(): void {
    clearTimeout(this.#skipTimer);
    this.#skipping.set(false);
    this.#skippedTo = null;
  }

  /** The key that skips while it is held was let go. */
  releaseSkip(): void {
    if (this.#held) this.stopSkip();
  }

  /** What Studio asks for. */
  remote(command: unknown): void {
    try {
      const step = this.#session.remote(command);
      this.#replaying.set(this.#session.replaying);
      this.#know();
      if (step !== null) this.#play(step);
    } catch (error) {
      this.#say(message(error));
    }
  }

  // Pages

  /** The menu, at the page a reader mostly wants. */
  openMenu(): void {
    this.openPage(this.#replaying() ? "settings" : "save");
  }

  openPage(page: PageName): void {
    if (!this.#pages().includes(page)) {
      if (this.#replaying()) this.#say(t("notice.replay"));
      return;
    }
    this.stopSkip();
    this.#hidden.set(false);
    if (this.#page() === null) this.sound("open");
    if (page !== "gallery") this.playMusic(null);
    this.#page.set(page);
  }

  /** Shows an entry of the glossary. `among` are those it stands with. */
  look(key: string, among: readonly string[] = [key]): void {
    this.stopSkip();
    this.#hidden.set(false);
    this.sound(this.#lookup() === null ? "open" : "press");
    this.#lookup.set({ key, among, from: null });
  }

  /** Follows a word in the text of the entry that is open. */
  followTerm(key: string): void {
    const from = this.#lookup();
    if (key === from?.key) return;
    this.sound("press");
    this.#lookup.set({ key, among: [key], from });
  }

  /** Back to the entry that led here, or else to what the glossary lies over. */
  lookBack(): void {
    this.sound("close");
    this.#lookup.update((lookup) => lookup?.from ?? null);
    this.#release();
  }

  closeLookup(): void {
    if (this.#lookup() !== null) this.sound("close");
    this.#lookup.set(null);
    this.#release();
  }

  /** The words of the current beat that can be looked up, each once. */
  termsHere(): string[] {
    const beat = this.#view()?.beat;
    const said = beat?.type === "line" ? [beat] : beat?.type === "choice" ? [beat.prompt, ...beat.options] : [];
    const terms = said.flatMap((words) => words?.runs ?? []).flatMap(({ term }) => (term === undefined ? [] : [term]));
    return [...new Set(terms)];
  }

  /** What the key and the quick action for it do: explains the words of the current beat, or opens the page. */
  openGlossary(): void {
    if (!this.#game().glossary) return;
    const here = this.termsHere();
    if (here.length > 0) this.look(here[0]!, here);
    else this.openPage("glossary");
  }

  /** Has the player read aloud, or no longer. */
  async toggleVoicing(): Promise<void> {
    const { voicing } = this;
    const { self_voicing } = this.#preferences();
    const on = !self_voicing.on;
    if (on) await voicing.open();
    if (on && voicing.voices() === null) return this.#say(t("settings.voicingNone"));
    this.setPreferences({ self_voicing: { ...self_voicing, on } });
    // Once it is on it says so itself.
    if (!on) voicing.last(t("voicing.off"));
  }

  /** Says what is on the stage. Without a voice of the player's own it is written, where a screen reader finds it. */
  describe(): void {
    if (this.voicing.on()) this.voicing.tell([describe(this)], this.#game().language);
    else this.#say(describe(this));
  }

  /** What a key or a button can do in this game. */
  keys(): readonly KeyEntry[] {
    return keysOf(this.#game(), this.voicing.there);
  }

  controllerFound(): void {
    if (!this.#controller()) this.#controller.set(true);
  }

  /** The controller is gone, or its battery is empty: nothing goes on by itself. */
  controllerLost(): void {
    this.stopSkip();
    if (this.#auto()) this.toggleAuto();
    this.#say(t("notice.controllerLost"));
  }

  /** Whether the player is somewhere else, as in another window. The time for a choice waits for them. */
  setAway(away: boolean): void {
    this.#away = away;
  }

  closePage(): void {
    if (this.#page() !== null) this.sound("close");
    this.playMusic(null);
    this.#page.set(null);
    this.#release();
    void this.flush();
  }

  /** Makes a sound of the interface, where the theme has one for it. Of several at once one is heard. */
  sound(of: InterfaceSound): void {
    if (this.#game().theme.sounds[of] === undefined) return;
    if (of === "move" && performance.now() - this.#soundedAt < QUIET_MS) return;
    const waits = this.#sounding !== null;
    if (this.#sounding === null || SOUNDS.indexOf(of) > SOUNDS.indexOf(this.#sounding)) this.#sounding = of;
    if (waits) return;
    queueMicrotask(() => {
      const sound = this.#sounding;
      this.#sounding = null;
      if (sound === null) return;
      if (sound !== "move") this.#soundedAt = performance.now();
      this.#sound.run(this.#session.interfaceSound(sound));
    });
  }

  /** Plays a piece of the music room, or gives back the music that belongs here. */
  playMusic(piece: Piece | null): void {
    if (piece === null && this.#music() === null) return;
    this.#sound.run(this.#session.playMusic(piece?.key ?? null));
    this.#showMusic(piece);
  }

  #showMusic(piece: Piece | null): void {
    this.#music.set(piece);
    showPiece(piece, this.#game().title, () => this.playMusic(null));
  }

  /** The music room is left, and the runtime sees to the music itself. */
  #endMusic(): void {
    if (this.#music() !== null) this.#showMusic(null);
  }

  /** Asks before `question.run`. */
  ask(question: Question): void {
    this.stopSkip();
    this.sound("open");
    this.#question.set(question);
  }

  answer(yes: boolean, text = ""): void {
    const question = this.#question();
    this.sound(yes ? "press" : "close");
    this.#question.set(null);
    this.#release();
    if (yes) question?.run(text);
  }

  backlog() {
    return this.#session.backlog();
  }

  gallery() {
    return this.#session.gallery();
  }

  /** The map of the story, in its language; `null` in a game without one. */
  storyMap(): StoryMap | null {
    this.#game();
    this.#view();
    return this.#session.storyMap();
  }

  /** Goes back to a part of the map, and asks first where that would lose the way the player came. */
  askRevisit({ id, title, revisit }: Pick<MapPart, "id" | "title" | "revisit">): void {
    if (id === null) return;
    if (!revisit) {
      this.sound("press");
      this.#say(t("map.unkept"));
      return;
    }
    const run = () => {
      this.stopSkip();
      this.#auto.set(false);
      this.#command(() => this.#session.revisit(id));
      if (this.#step?.level === "label_start") this.#say(t("notice.changed"));
    };
    if (this.#screen() === "title") {
      run();
      return;
    }
    this.ask({ title: t("ask.mapTitle", { title: title ?? "" }), message: t("ask.mapMessage"), action: t("ask.goBack"), run });
  }

  /** Reads a scene of the gallery again. The story, or the title screen, waits until it is over. */
  replay(index: number): void {
    let step: Step;
    try {
      step = this.#session.replay(index);
    } catch (error) {
      this.#say(message(error));
      return;
    }
    this.stopSkip();
    this.#auto.set(false);
    this.#replaying.set(true);
    this.#play(step);
  }

  /** Goes back to where the story waits, and to the gallery the replay was started from. */
  endReplay(): void {
    if (!this.#replaying()) return;
    this.stopSkip();
    this.#auto.set(false);
    const step = this.#session.endReplay();
    this.#replaying.set(false);
    if (step === null) this.toTitle();
    else this.#play(step);
    this.openPage("gallery");
  }

  glossary(): Glossary {
    return this.#session.glossary();
  }

  /** An entry of the glossary, in the language of the story. */
  entry(key: string): GlossaryEntry {
    this.#game();
    return this.#session.term(key);
  }

  variables(): { [name: string]: Json } {
    return this.#session.variables();
  }

  replayVoice(voice: Voice): void {
    this.#sound.run(this.#session.replayVoice(voice));
    this.#speak();
  }

  setPreferences(change: Partial<Preferences>): void {
    const { language, subtitles, choice_time } = this.#preferences();
    this.#session.setPreferences({ ...this.#preferences(), ...change });
    const now = this.#session.preferences();
    this.#preferences.set(now);
    this.#sound.configure(this.#session.audioConfig());
    if (now.language !== language || now.subtitles !== subtitles) this.#retell();
    if (now.choice_time !== choice_time) this.#restartClock(choice_time);
    this.#flushSoon();
  }

  /** Takes up what the game is now. The interface follows its language. */
  #know(): void {
    const told = this.#game().language;
    this.#game.set(this.#session.game);
    const { language, menu } = this.#game();
    if (language === told) return;
    this.#onLanguage(language, menu);
    void this.#loadSaves();
  }

  /** Shows everything in the player's languages, where the story stands. */
  #retell(): void {
    this.#know();
    if (this.#step === null) return;
    // A line that is being written is shown whole: its other half would be in another language.
    const line = this.#entered ? this.#line() : null;
    if (line !== null && line.state() !== "done") {
      const click = this.#session.interrupt();
      if (click.type === "snapped") this.#snap(click.frame);
    }
    const view = this.#session.view;
    const { beat } = view;
    // What has no words goes on as it is, such as a screen the player is typing into.
    const says = beat.type === "line" || beat.type === "choice" || beat.type === "ended";
    this.#step.view = says ? view : { ...view, beat: this.#step.view.beat };
    if (this.#entered) {
      batch(() => {
        if (beat.type === "line") {
          const whole = this.#typewriter(beat, "restore", this.#turn);
          whole.finish();
          this.#line.set(whole);
        }
        this.#view.set(this.#step!.view);
      });
    }
    this.#preload();
  }

  // Saves

  async save(slot: string): Promise<void> {
    if (this.#replaying()) {
      this.#say(t("notice.replay"));
      return;
    }
    if (this.#saves().get(slot)?.locked) {
      this.#say(t("notice.locked"));
      return;
    }
    try {
      const info = await this.#session.save(slot);
      if (info === null) {
        this.#say(t("notice.full"));
      } else {
        this.#saves.update((saves) => new Map(saves).set(slot, info));
        this.#say(t("notice.saved"));
      }
    } catch (error) {
      this.#say(t("notice.notSaved", { reason: message(error) }));
    }
    await this.flush();
  }

  /** Loads a save, and asks first where that would lose the way the player came. */
  askLoad(slot: string): void {
    if (this.#replaying()) {
      this.#say(t("notice.replay"));
      return;
    }
    if (this.#screen() === "title") {
      void this.load(slot);
      return;
    }
    this.ask({
      title: t("ask.loadTitle"),
      message: t("ask.loadMessage"),
      action: t("page.load"),
      run: () => void this.load(slot),
    });
  }

  askTitle(): void {
    this.ask({
      title: t("ask.titleTitle"),
      message: this.#preferences().autosave ? t("ask.titleKept") : t("ask.titleMessage"),
      action: t("ask.return"),
      run: () => this.toTitle(),
    });
  }

  async load(slot: string): Promise<void> {
    this.stopSkip();
    this.#auto.set(false);
    try {
      const step = await this.#session.load(slot);
      this.#play(step);
      if (step.level === "label_start") this.#say(t("notice.changed"));
    } catch (error) {
      this.#say(t("notice.notLoaded", { reason: message(error) }));
    }
  }

  async deleteSave(slot: string): Promise<void> {
    try {
      await this.#session.deleteSave(slot);
    } catch (error) {
      this.#say(this.#saves().get(slot)?.locked ? t("notice.locked") : message(error));
      return;
    }
    this.#saves.update((saves) => new Map([...saves].filter(([key]) => key !== slot)));
    // There may be room for the profile now.
    this.#toldSaves = false;
    await this.flush();
  }

  /** Has the game save this moment by itself, if there is anything new to save. */
  async autosave(): Promise<void> {
    try {
      const info = await this.#session.autosave();
      if (info === null) return;
      this.#saves.update((saves) => new Map(saves).set(info.slot, info));
      this.#toldSaves = false;
    } catch (error) {
      console.warn("the game did not save by itself:", message(error));
      if (this.#toldSaves) return;
      this.#toldSaves = true;
      this.#say(t("notice.noAutosave"));
    }
  }

  /** Has the player write a note on the save in `slot`, which the interface calls `name`. */
  askNote(slot: string, name: string): void {
    this.ask({
      title: t("saves.noteTitle", { slot: name }),
      message: t("saves.noteMessage"),
      action: t("saves.noteKeep"),
      field: { label: t("saves.note"), value: this.#saves().get(slot)?.note ?? "", most: NOTE },
      run: (note) => void this.markSave(slot, { note }),
    });
  }

  /** Writes a note on a save, or locks it. */
  async markSave(slot: string, mark: { note?: string; locked?: boolean }): Promise<void> {
    try {
      const info = await this.#session.markSave(slot, mark);
      this.#saves.update((saves) => new Map(saves).set(slot, info));
    } catch (error) {
      this.#say(t("notice.notSaved", { reason: message(error) }));
    }
  }

  /** Gives the player all their saves as one file. */
  async exportSaves(): Promise<void> {
    try {
      const text = await this.#session.exportSaves();
      if (text === null) return;
      // What no system takes in a file's name is left out.
      const name = this.#game().title.replace(/[\\/:*?"<>|\u0000-\u001f]/g, "").trim() || "Kuroko";
      if (await saveFile(`${name}.saves.json`, text)) this.#say(t("notice.exported"));
    } catch (error) {
      this.#say(t("notice.notExported", { reason: message(error) }));
    }
  }

  /** Takes the saves of a file the player picks into slots that are empty. */
  async importSaves(): Promise<void> {
    try {
      const text = await openFile();
      if (text === null) return;
      const came = await this.#session.importSaves(text, OWN_SLOTS);
      if (came.result === "added") await this.#loadSaves();
      this.#say(this.#cameOf(came));
    } catch (error) {
      this.#say(t("notice.notImported", { reason: message(error) }));
    }
  }

  #cameOf(came: Import): string {
    switch (came.result) {
      case "added":
        return came.added === 0 ? t("import.known") : t("import.added", { count: came.added });
      case "foreign":
        return t("import.foreign", { title: came.title });
      case "newer":
        return t("import.newer");
      case "no_slots":
        return t("import.noSlots", { needed: came.needed, free: came.free });
      case "full":
        return t("import.full");
      case "damaged":
        return t("import.damaged");
    }
  }

  /** Keeps the profile on the device. */
  async flush(): Promise<void> {
    clearTimeout(this.#flushTimer);
    this.#flushTimer = undefined;
    try {
      await this.#session.flush();
      this.#told = false;
    } catch (error) {
      console.warn("the player's profile was not kept:", message(error));
      // It is tried again later, but one word of it is enough.
      if (this.#told) return;
      this.#told = true;
      this.#say(t("notice.notKept"));
    }
  }

  async #loadSaves(): Promise<void> {
    const saves = await this.#session.saves();
    this.#saves.set(new Map(saves.map((save) => [save.slot, save])));
  }

  #flushSoon(): void {
    if (this.#flushTimer === undefined) this.#flushTimer = setTimeout(() => void this.flush(), FLUSH_MS);
  }

  // Playing a step

  /** Whether the story took the command. */
  #command(run: () => Step): boolean {
    let step: Step;
    try {
      step = run();
    } catch (error) {
      console.error(error);
      this.#say(message(error));
      return false;
    }
    this.#play(step);
    return true;
  }

  /** Ends what the last turn was doing and starts a new one. */
  #take(): number {
    this.#line()?.stop();
    this.decided();
    this.#time.set(null);
    this.#fallback.set(null);
    this.#turn += 1;
    return this.#turn;
  }

  #play(step: Step): void {
    const turn = this.#take();
    this.#endMusic();
    for (const notice of step.notices) console.warn(notice);
    this.#step = step;
    this.#entered = false;
    this.#finished.set(false);
    this.#flushSoon();
    if (this.#screen() !== "story" || this.#page() !== null || this.#lookup() !== null) {
      batch(() => {
        this.#screen.set("story");
        this.#page.set(null);
        this.#lookup.set(null);
        this.#hidden.set(false);
      });
      this.#release();
    }
    void this.#frames(step, turn);
  }

  async #frames(step: Step, turn: number): Promise<void> {
    let frame: Frame | null = step.frame;
    while (frame !== null) {
      const pictures = step.instant ? null : this.#pictures(frame.snapshot);
      if (pictures !== null) {
        await pictures;
        if (turn !== this.#turn) return;
      }
      if (frame.last) break;
      this.#show(frame, step.instant);
      this.#staging.set(true);
      await sleep(frame.hold_ms);
      await this.#pagesClosed();
      if (turn !== this.#turn) return;
      frame = this.#session.nextFrame();
    }
    batch(() => {
      if (frame !== null) this.#show(frame, step.instant);
      this.#enter(step.view, step.instant ? "restore" : "play", turn);
    });
  }

  /** Everything the click cut short takes its place. */
  #snap(frame: Frame): void {
    const step = this.#step;
    if (step === null) return;
    const line = this.#entered ? this.#line() : null;
    const turn = this.#take();
    batch(() => {
      this.#show(frame, true);
      if (line === null) {
        this.#enter(step.view, "click", turn);
      } else {
        line.finish();
        this.#lineShown(step.view.beat, "click", turn);
      }
    });
  }

  #show(frame: Frame, instant: boolean): void {
    this.#sound.run(frame.audio);
    this.#stage.set({ snapshot: frame.snapshot, cues: frame.cues, instant });
  }

  #enter(view: View, entrance: Entrance, turn: number): void {
    const { beat, page } = view;
    if (beat.type === "ended" && this.#replaying()) {
      // Not while the last step is still being shown.
      queueMicrotask(() => turn === this.#turn && this.endReplay());
      return;
    }
    this.#entered = true;
    // What is gone back to was read, and so was what a save was made at.
    this.#readLast = beat.type === "line" ? view.seen : entrance === "restore" || this.#readLast;
    this.#readOnPage.length = Math.min(this.#readOnPage.length, page.length);
    if (beat.type === "line" && (view.mode === "nvl" || view.mode === "chat")) this.#readOnPage[page.length - 1] = view.seen;
    const line = beat.type === "line" ? this.#typewriter(beat, entrance, turn) : null;
    this.#staging.set(false);
    this.#line.set(line);
    this.#view.set(view);
    if (beat.type === "line" && line !== null) {
      if (beat.voice !== null && entrance === "play") this.#speak();
      if (entrance === "play") {
        line.start();
      } else {
        line.finish();
        this.#lineShown(beat, entrance, turn);
      }
    } else if (beat.type === "wait") {
      void this.#pause(beat.duration_ms, entrance === "click" && !beat.locked, turn);
    } else if (beat.type === "video") {
      if (entrance === "click" && beat.skippable) this.videoEnded();
      else if (beat.path === null) void this.#pause(MISSING_VIDEO_MS, false, turn);
    } else if (beat.type === "call" && beat.kind === "logic") {
      void this.#runFunction(beat, turn);
    } else if (beat.type === "choice") {
      this.#startClock(beat);
    }
    if (beat.type === "ended") {
      this.#endedAt = performance.now();
      void this.flush();
    }
    if (this.#step?.autosave) void this.autosave();
    this.#preload();
    this.#onBeat();
  }

  /**
   * Lets the mouths on the stage follow the voices that play now, until they end. Asking for that end is also what lets
   * the music come back up.
   */
  #speak(): void {
    const ended = this.#sound.voiceEnd();
    clearInterval(this.#mouthTimer);
    if (!this.#stage()?.snapshot.characters.some(({ mouth }) => mouth !== undefined)) return;
    const timer = setInterval(() => this.#mouths.set(this.#sound.mouths()), MOUTH_MS);
    this.#mouthTimer = timer;
    void ended.then(() => {
      if (this.#mouthTimer === timer) this.#quiet();
    });
  }

  #quiet(): void {
    clearInterval(this.#mouthTimer);
    this.#mouths.set(SILENCE.mouths);
  }

  /** Characters per second. A message on a phone comes whole. */
  #speed(): number {
    return this.#step?.view.mode === "chat" ? 0 : this.#preferences().text_speed;
  }

  #typewriter(beat: Beat & { type: "line" }, entrance: Entrance, turn: number): Typewriter {
    return new Typewriter(beat.runs, beat.marks, {
      speed: () => this.#speed(),
      onCue: () => {
        const frame = this.#session.nextCue();
        if (frame === null) return 0;
        this.#show(frame, false);
        return frame.hold_ms;
      },
      onDone: () => this.#lineShown(beat, entrance, turn),
    });
  }

  #lineShown(beat: Beat, entrance: Entrance, turn: number): void {
    this.#session.finishBeat();
    if (beat.type !== "line") return;
    if (beat.auto_advance && entrance !== "restore") {
      // After the text has been shown, not with its last character.
      void this.#readAloud().then(() => this.#pause(0, false, turn));
      return;
    }
    this.#finished.set(true);
    void this.#advanceByItself(turn);
  }

  /** Waits until the player's own voice has read the line. */
  async #readAloud(): Promise<void> {
    if (!this.voicing.on()) return;
    // It begins once the line is there.
    await sleep(VOICE_BEGINS_MS);
    await this.voicing.done();
  }

  /** Goes on after `ms`, or at once. */
  async #pause(ms: number, cut: boolean, turn: number): Promise<void> {
    if (!cut) await sleep(ms);
    await this.#pagesClosed();
    if (turn !== this.#turn) return;
    this.#session.finishBeat();
    this.#command(() => this.#session.advance());
  }

  /** Goes on for a player in auto mode: after the voice, and after the time they chose. */
  async #advanceByItself(turn: number): Promise<void> {
    const beat = this.#step?.view.beat;
    if (!this.#auto() || beat?.type !== "line") return;
    const { auto_delay_ms } = this.#preferences();
    const reading = this.#speed() === 0 && !this.voicing.on() ? (graphemes(plain(beat.runs)).length / READING_SPEED) * 1000 : 0;
    await Promise.all([this.#sound.voiceEnd(), sleep(reading), this.#readAloud()]);
    do {
      await sleep(auto_delay_ms);
      await this.#pagesClosed();
      if (turn !== this.#turn || !this.#auto()) return;
    } while (this.#turnReel());
    this.#command(() => this.#session.advance());
  }

  #skip(): void {
    const beat = this.#step?.view.beat.type;
    const passes = beat === "line" || beat === "wait" || beat === "video";
    if (!this.#skipping() || !passes || !this.#command(() => this.#session.skipAhead())) {
      this.stopSkip();
      return;
    }
    const step = this.#step;
    if (step?.instant) {
      this.#skipTimer = setTimeout(() => this.#skip(), SKIP_MS);
      return;
    }
    this.stopSkip();
    if (step?.view.beat.type === "choice") this.#skippedTo = step;
    this.#sayUnread();
  }

  #sayUnread(): void {
    const view = this.#step?.view;
    if (view?.beat.type === "line" && !view.seen) this.#say(t("notice.unread"));
  }

  // The time for a choice

  /** Starts the time of a menu that has a limit, with `part` of it left. */
  #startClock({ limit }: ChoiceBeat, part = 1): void {
    const total = (limit?.timeout_ms ?? 0) * this.#preferences().choice_time;
    if (limit === undefined || total <= 0) return;
    this.#clock = { total, left: total * part, at: performance.now(), fallback: limit.default };
    this.#tick(this.#clock);
  }

  /** Counts what passed. It stands still while the player does not see the menu. */
  #tick(clock: Clock): void {
    const now = performance.now();
    // Who has the options read to them has heard them all before it runs.
    if (!this.covered() && !this.#hidden() && !this.#away && !this.voicing.speaking()) clock.left = Math.max(0, clock.left - (now - clock.at));
    clock.at = now;
    const [seconds, part] = [Math.ceil(clock.left / 1000), clock.left / clock.total];
    if (part !== this.#time()?.part) this.#time.set({ seconds, part });
    if (clock.left > 0) {
      this.#clockTimer = setTimeout(() => this.#tick(clock), Math.min(CLOCK_MS, Math.ceil(clock.left)));
      return;
    }
    this.#clock = null;
    // It is seen for a moment, as an option the player chose.
    this.#fallback.set(clock.fallback);
    this.#clockTimer = setTimeout(() => this.choose(clock.fallback), motion.base);
  }

  /** Gives a menu that is open as much of the new time as was left of the old. */
  #restartClock(before: number): void {
    const beat = this.#entered ? this.#step?.view.beat : null;
    const clock = this.#clock;
    if (beat?.type !== "choice" || beat.limit === undefined || this.#fallback() !== null) return;
    const part = clock === null ? 1 : clock.left / clock.total;
    // One that no longer counts, as an option was chosen, does not start again.
    if (clock === null && before > 0) return;
    this.decided();
    this.#time.set(null);
    this.#startClock(beat, part);
  }

  async #runFunction(call: CallBeat, turn: number): Promise<void> {
    const name = call.target;
    const run = this.custom.functions.get(name);
    let value: Json | undefined;
    try {
      if (run === undefined && !this.custom.elsewhere) throw new Error(t("call.unknown"));
      value = run === undefined ? this.#session.mockReturn(name) : await run(call.args);
    } catch (error) {
      console.error(`${name}:`, error);
      this.#say(`${name}: ${message(error)}`);
      value = this.#session.mockReturn(name);
    }
    if (turn === this.#turn) this.complete(call.id, value);
  }

  /** A part of the player that the game brings does not work: the player shows its own. */
  partFailed(part: keyof Parts, error: unknown): void {
    console.error(`the game's own ${part}:`, error);
    this.#say(t("part.failed", { reason: message(error) }));
  }

  /** What a call returns when its screen is missing. */
  mockReturn(target: string): Json {
    return this.#session.mockReturn(target);
  }

  /** Has the pictures of the stage loaded by who draws it; `null` when that are views again. */
  loadWith(load: ((file: string) => Promise<void>) | null): void {
    this.#ahead = load;
  }

  // Waiting

  /** Time stands still while something covers the story. */
  #pagesClosed(): Promise<void> | undefined {
    if (!this.covered()) return undefined;
    return new Promise((resolve) => this.#closed.push(resolve));
  }

  #release(): void {
    if (this.covered()) return;
    for (const resolve of this.#closed.splice(0)) resolve();
  }

  /** The pictures the snapshot needs that were never loaded, or `null`. */
  #pictures(snapshot: StageSnapshot): Promise<unknown> | null {
    const files = this.#ahead === null ? ({ layers }: CharacterSnapshot) => layers : filesOf;
    const paths = [snapshot.backdrop?.path, ...spritesOf(snapshot).flatMap(files)];
    const missing = paths.filter((path): path is string => path != null && !this.#loaded.has(path));
    if (missing.length === 0) return null;
    return Promise.race([Promise.all(missing.map((path) => this.#picture(path))), sleep(PICTURES_MS)]);
  }

  async #picture(path: string): Promise<void> {
    try {
      await (this.#ahead === null ? this.#prefetch(this.url(path)) : this.#ahead(this.file(path)));
    } catch (error) {
      console.warn(`${path} did not load:`, message(error));
    }
    this.#loaded.add(path);
  }

  #preload(): void {
    const paths = this.#session.upcoming();
    this.#sound.preload(paths.filter((path) => path.startsWith("assets/audio/")));
    // Only the graphics card opens models.
    const loads = (path: string) => IMAGE.test(path) || (this.#ahead !== null && MODEL.test(path));
    for (const path of paths) if (loads(path) && !this.#loaded.has(path)) void this.#picture(path);
  }

  #say(text: string): void {
    this.#notice.set({ id: (this.#notice()?.id ?? 0) + 1, text });
  }
}
