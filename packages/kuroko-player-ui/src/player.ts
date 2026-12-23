import { type Accessor, batch, Image, type Signal, signal } from "nsh";
import { t } from "nsh/i18n";

import { type CustomUi, NO_CUSTOM_UI, type Parts } from "./runtime/custom";
import type { PageName } from "./runtime/game-ui";
import type {
  Beat,
  CallBeat,
  Frame,
  GameInfo,
  Json,
  Preferences,
  SaveInfo,
  Session,
  StageSnapshot,
  Step,
  View,
  Voice,
} from "./runtime/protocol";
import { spritesOf } from "./runtime/protocol";
import type { Sound } from "./runtime/sound";
import type { StageState } from "./stage/StageRenderer";
import { graphemes, plain } from "./text";
import { Typewriter } from "./typewriter";

export type { PageName };

/** How a beat starts: played, cut short by a click, or shown again as after a rollback. */
type Entrance = "play" | "click" | "restore";

/** Something to ask before it is done. */
export interface Question {
  title: string;
  message: string;
  /** What the button that does it says. */
  action: string;
  danger?: boolean;
  run: () => void;
}

export interface PlayerOptions {
  session: Session;
  sound: Sound;
  /** The URL of a project-relative file. */
  url: (path: string) => string;
  custom?: CustomUi;
  /** Loads an image ahead of showing it. */
  loadImage?: (url: string) => Promise<void>;
  /** Hears after each beat, as Studio does. */
  onBeat?: () => void;
  /** The device's languages, best first: the story starts in the first the game has. */
  languages?: readonly string[];
  /** Hears which language the story is told in, once it is open and after each change. */
  onLanguage?: (language: string) => void;
}

export const QUICK_SLOT = "quick";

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
const IMAGE = /\.(png|jpe?g|webp|avif|gif|svg)$/i;

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

/**
 * One player at one game: plays the runtime's steps in time and takes the player's commands. It decides nothing about
 * the story. Every step has a turn; what a turn still had to do is dropped once a new one starts.
 */
export class Player {
  readonly url: (path: string) => string;
  readonly custom: CustomUi;
  readonly #session: Session;
  readonly #sound: Sound;
  #loadImage: (url: string) => Promise<void>;
  readonly #prefetch: (url: string) => Promise<void>;
  /** When the ending was reached, on the clock of `performance.now()`. */
  #endedAt = 0;
  readonly #onBeat: () => void;
  readonly #languages: readonly string[];
  readonly #onLanguage: (language: string) => void;

  readonly #game: Signal<GameInfo>;
  readonly #preferences: Signal<Preferences>;
  readonly #screen = signal<"title" | "story">("title");
  readonly #page = signal<PageName | null>(null);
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

  #turn = 0;
  /** The step being played; `view` follows once its staging is over. */
  #step: Step | null = null;
  /** Whether the step's beat has started, its staging over. */
  #entered = false;
  /** Whether the player knows that their profile is not kept. */
  #told = false;
  #loaded = new Set<string>();
  #closed: (() => void)[] = [];
  #flushTimer: number | undefined;
  #skipTimer: number | undefined;

  constructor(options: PlayerOptions) {
    this.url = options.url;
    this.custom = options.custom ?? NO_CUSTOM_UI;
    this.#session = options.session;
    this.#sound = options.sound;
    this.#prefetch = options.loadImage ?? ((url) => Image.prefetch(url));
    this.#loadImage = this.#prefetch;
    this.#onBeat = options.onBeat ?? (() => {});
    this.#languages = options.languages ?? [];
    this.#onLanguage = options.onLanguage ?? (() => {});
    this.#game = signal(options.session.game);
    this.#preferences = signal(options.session.preferences());
  }

  // What the screens show

  get game(): Accessor<GameInfo> {
    return this.#game;
  }
  get screen(): Accessor<"title" | "story"> {
    return this.#screen;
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
  /** The latest short message to the player. */
  get notice(): Accessor<{ id: number; text: string } | null> {
    return this.#notice;
  }
  /** What the player is asked now. */
  get question(): Accessor<Question | null> {
    return this.#question;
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
    this.#onLanguage(this.#game().language);
    this.#sound.configure(this.#session.audioConfig());
    await this.#loadSaves();
    if (this.#step === null) this.toTitle();
    if (!whole) this.#say(t("notice.damaged"));
  }

  dispose(): void {
    this.#take();
    void this.flush();
    this.#sound.dispose();
  }

  toTitle(): void {
    this.#take();
    batch(() => {
      this.#screen.set("title");
      this.#page.set(null);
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
    if (this.#covered || this.#step === null) return;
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
    const { type } = this.#step.view.beat;
    if (type === "ended") {
      if (performance.now() - this.#endedAt > ENDING_MS) this.toTitle();
    } else if (type === "line" || type === "wait" || type === "video") this.#command(() => this.#session.advance());
  }

  choose(index: number): void {
    this.#command(() => this.#session.choose(index));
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

  toggleAuto(): void {
    this.stopSkip();
    this.#auto.update((auto) => !auto);
    if (this.#finished()) void this.#advanceByItself(this.#turn);
  }

  startSkip(): void {
    if (this.#skipping() || this.#screen() !== "story" || this.#page() !== null) return;
    batch(() => {
      this.#auto.set(false);
      this.#hidden.set(false);
      this.#skipping.set(true);
    });
    this.#skip();
  }

  stopSkip(): void {
    clearTimeout(this.#skipTimer);
    this.#skipping.set(false);
  }

  /** What Studio asks for. */
  remote(command: unknown): void {
    try {
      const step = this.#session.remote(command);
      this.#know();
      if (step !== null) this.#play(step);
    } catch (error) {
      this.#say(message(error));
    }
  }

  // Pages

  openPage(page: PageName): void {
    this.stopSkip();
    this.#hidden.set(false);
    this.#page.set(page);
  }

  closePage(): void {
    this.#page.set(null);
    this.#release();
    void this.flush();
  }

  /** Asks before `question.run`. */
  ask(question: Question): void {
    this.stopSkip();
    this.#question.set(question);
  }

  answer(yes: boolean): void {
    const question = this.#question();
    this.#question.set(null);
    this.#release();
    if (yes) question?.run();
  }

  backlog() {
    return this.#session.backlog();
  }

  gallery() {
    return this.#session.gallery();
  }

  variables(): { [name: string]: Json } {
    return this.#session.variables();
  }

  replayVoice(voice: Voice): void {
    this.#sound.run(this.#session.replayVoice(voice));
    void this.#sound.voiceEnd();
  }

  setPreferences(change: Partial<Preferences>): void {
    const { language, subtitles } = this.#preferences();
    this.#session.setPreferences({ ...this.#preferences(), ...change });
    const now = this.#session.preferences();
    this.#preferences.set(now);
    this.#sound.configure(this.#session.audioConfig());
    if (now.language !== language || now.subtitles !== subtitles) this.#retell();
    this.#flushSoon();
  }

  /** Takes up what the game is now. The interface follows its language. */
  #know(): void {
    const told = this.#game().language;
    this.#game.set(this.#session.game);
    const { language } = this.#game();
    if (language === told) return;
    this.#onLanguage(language);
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
      message: t("ask.titleMessage"),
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
    await this.#session.deleteSave(slot);
    this.#saves.update((saves) => new Map([...saves].filter(([key]) => key !== slot)));
    // There may be room for the profile now.
    await this.flush();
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
    this.#turn += 1;
    return this.#turn;
  }

  #play(step: Step): void {
    const turn = this.#take();
    for (const notice of step.notices) console.warn(notice);
    this.#step = step;
    this.#entered = false;
    this.#finished.set(false);
    this.#flushSoon();
    if (this.#screen() !== "story" || this.#page() !== null) {
      batch(() => {
        this.#screen.set("story");
        this.#page.set(null);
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
    const { beat } = view;
    this.#entered = true;
    const line = beat.type === "line" ? this.#typewriter(beat, entrance, turn) : null;
    this.#staging.set(false);
    this.#line.set(line);
    this.#view.set(view);
    if (beat.type === "line" && line !== null) {
      // Asking when the voice ends is also what lets the music come back up.
      if (beat.voice !== null && entrance === "play") void this.#sound.voiceEnd();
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
    }
    if (beat.type === "ended") {
      this.#endedAt = performance.now();
      void this.flush();
    }
    this.#preload();
    this.#onBeat();
  }

  #typewriter(beat: Beat & { type: "line" }, entrance: Entrance, turn: number): Typewriter {
    return new Typewriter(beat.runs, beat.marks, {
      speed: () => this.#preferences().text_speed,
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
      void this.#pause(0, false, turn);
      return;
    }
    this.#finished.set(true);
    void this.#advanceByItself(turn);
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
    const { auto_delay_ms, text_speed } = this.#preferences();
    const reading = text_speed === 0 ? (graphemes(plain(beat.runs)).length / READING_SPEED) * 1000 : 0;
    await Promise.all([this.#sound.voiceEnd(), sleep(reading)]);
    await sleep(auto_delay_ms);
    await this.#pagesClosed();
    if (turn === this.#turn && this.#auto()) this.#command(() => this.#session.advance());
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
    if (step?.view.beat.type === "line" && !step.view.seen) this.#say(t("notice.unread"));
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
  loadWith(load: ((url: string) => Promise<void>) | null): void {
    this.#loadImage = load ?? this.#prefetch;
  }

  // Waiting

  /** Time stands still while a menu page or a question covers the story. */
  #pagesClosed(): Promise<void> | undefined {
    if (!this.#covered) return undefined;
    return new Promise((resolve) => this.#closed.push(resolve));
  }

  get #covered(): boolean {
    return this.#page() !== null || this.#question() !== null;
  }

  #release(): void {
    if (this.#covered) return;
    for (const resolve of this.#closed.splice(0)) resolve();
  }

  /** The pictures the snapshot needs that were never loaded, or `null`. */
  #pictures(snapshot: StageSnapshot): Promise<unknown> | null {
    const paths = [snapshot.backdrop?.path, ...spritesOf(snapshot).flatMap((sprite) => sprite.layers)];
    const missing = paths.filter((path): path is string => path != null && !this.#loaded.has(path));
    if (missing.length === 0) return null;
    return Promise.race([Promise.all(missing.map((path) => this.#picture(path))), sleep(PICTURES_MS)]);
  }

  async #picture(path: string): Promise<void> {
    try {
      await this.#loadImage(this.url(path));
    } catch (error) {
      console.warn(`${path} did not load:`, message(error));
    }
    this.#loaded.add(path);
  }

  #preload(): void {
    const paths = this.#session.upcoming();
    this.#sound.preload(paths.filter((path) => path.startsWith("assets/audio/")));
    for (const path of paths) if (IMAGE.test(path) && !this.#loaded.has(path)) void this.#picture(path);
  }

  #say(text: string): void {
    this.#notice.set({ id: (this.#notice()?.id ?? 0) + 1, text });
  }
}
