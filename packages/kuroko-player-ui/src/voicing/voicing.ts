// Reads aloud to who does not see the screen, or not well, and has no screen reader.

import { type Accessor, context, screenReaderEnabled, signal } from "nsh";

import { interfaceLanguage } from "../language";
import type { Preferences } from "../runtime/protocol";
import type { Manner, SpeechSource, SpokenVoice } from "./source";

interface Saying {
  text: string;
  language: string;
  /** What is new on the screen, and not the control the player is at. */
  news: boolean;
}

/** What gets the focus by itself this soon after something new came is said after it. */
const SETTLES_MS = 400;
/** One move to a control is told of in more than one way. */
const SAME_MS = 100;

/** The player's voice. It is silent until the player wants it, and while a screen reader is on: that says the same. */
export class Voicing {
  readonly #source: SpeechSource | null;
  readonly #preferences: Accessor<Preferences>;
  readonly #voices = signal<SpokenVoice[] | null | undefined>(undefined);
  readonly #speaking = signal(false);
  #opening: Promise<void> | null = null;
  #queue: Saying[] = [];
  #now: Saying | null = null;
  /** Counts up when everything is cut. */
  #turn = 0;
  #newsAt = Number.NEGATIVE_INFINITY;
  #control = { text: "", language: "", at: Number.NEGATIVE_INFINITY };
  #waiting: (() => void)[] = [];

  constructor(source: SpeechSource | null, preferences: Accessor<Preferences>) {
    this.#source = source;
    this.#preferences = preferences;
  }

  /** Whether this is a kind of device that can speak. */
  get there(): boolean {
    return this.#source !== null;
  }

  /** Whether it reads aloud now. */
  readonly on = (): boolean =>
    this.#source !== null && this.#preferences().self_voicing.on && this.#voices() !== null && !screenReaderEnabled();

  /** Whether something is being said. */
  get speaking(): Accessor<boolean> {
    return this.#speaking;
  }

  /** The voices of the device: `undefined` until it was asked, and `null` for none. */
  get voices(): Accessor<SpokenVoice[] | null | undefined> {
    return this.#voices;
  }

  /** Asks the device for its voices, once. */
  open(): Promise<void> {
    this.#opening ??= (async () => this.#voices.set((await this.#source?.open().catch(() => null)) ?? null))();
    return this.#opening;
  }

  /** Reads what is new on the screen, such as a line, in the place of all else. */
  tell(texts: readonly string[], language = interfaceLanguage()): void {
    if (!this.on()) return;
    // The control that already got the focus comes after it.
    const early = performance.now() - this.#control.at < SAME_MS ? this.#control : null;
    this.#cut();
    this.#newsAt = performance.now();
    this.#queue = texts.filter(Boolean).map((text) => ({ text, language, news: true }));
    if (early !== null) this.#queue.push({ text: early.text, language: early.language, news: false });
    void this.#go();
  }

  /** Reads something once all else was read. */
  add(text: string, language = interfaceLanguage()): void {
    if (!this.on() || text === "") return;
    this.#queue.push({ text, language, news: true });
    void this.#go();
  }

  /** Reads the control the player is at now. */
  at(text: string, language = interfaceLanguage()): void {
    if (!this.on() || text === "") return;
    const now = performance.now();
    if (text === this.#control.text && now - this.#control.at < SAME_MS) return;
    this.#control = { text, language, at: now };
    if (now - this.#newsAt < SETTLES_MS) this.#queue = this.#queue.filter(({ news }) => news);
    else this.#cut();
    this.#queue.push({ text, language, news: false });
    void this.#go();
  }

  /** Says goodbye: this is heard although the player wants no more. */
  last(text: string): void {
    if (this.#source === null || screenReaderEnabled()) return;
    this.#cut();
    this.#queue = [{ text, language: interfaceLanguage(), news: true }];
    void this.#go();
  }

  stop(): void {
    this.#cut();
    this.#rest();
  }

  /** Waits until everything was said. */
  done(): Promise<void> {
    if (!this.#speaking()) return Promise.resolve();
    return new Promise((over) => this.#waiting.push(over));
  }

  #cut(): void {
    this.#turn += 1;
    this.#queue = [];
    if (this.#now !== null) this.#source?.stop();
    this.#now = null;
  }

  #rest(): void {
    if (this.#speaking()) this.#speaking.set(false);
    for (const over of this.#waiting.splice(0)) over();
  }

  async #go(): Promise<void> {
    if (this.#now !== null) return;
    const turn = this.#turn;
    for (let next = this.#queue.shift(); next !== undefined; next = this.#queue.shift()) {
      this.#now = next;
      if (!this.#speaking()) this.#speaking.set(true);
      await this.open();
      if (turn !== this.#turn) return;
      if (this.#voices() === null) break;
      await this.#source!.say(next.text, this.#manner(next.language)).catch((error) => console.warn("the voice:", error));
      if (turn !== this.#turn) return;
    }
    this.#now = null;
    this.#rest();
  }

  #manner(language: string): Manner {
    const { self_voicing, master_volume } = this.#preferences();
    return { language, voice: self_voicing.voice, speed: self_voicing.speed, volume: master_volume };
  }
}

/** What reads the controls around a component; `null` in a picture of the player. */
export const VoicingContext = context<Voicing | null>(null);
