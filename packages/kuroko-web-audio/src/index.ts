// Kuroko's 4-bus audio on the web: runs the VM's audio commands with the Web
// Audio API, as `kuroko-audio` does with kira on the other platforms.

import { Mixer } from "./mixer";
import { WebAudioOutput } from "./output";
import type { AudioBusConfig, AudioCommand, AudioEvent, Op } from "./protocol";
import { type AudioContext, type AudioNode, createContext, page } from "./webaudio";

export { Mixer } from "./mixer";
export type { AudioBusConfig, AudioCommand, AudioEvent, Bus, Op, Repeat, StartOp, Tone } from "./protocol";

/** The input that lets a browser play sound. */
const GESTURES = ["pointerdown", "pointerup", "touchend", "keydown"];

export interface WebAudioOptions {
  /** The settings to start with. */
  config: AudioBusConfig;
  /** The URL of a project-relative file. */
  url: (path: string) => string;
  /** The context to play in, and the node the sound goes to, such as an analyser. By default a new one's speakers. */
  output?: { context: AudioContext; destination: AudioNode };
  /** Hears of voice lines that ended. */
  onEvent?: (event: AudioEvent) => void;
}

/**
 * The audio of one game in a browser.
 *
 * Browsers keep pages silent until the player's first press or key. Music asked for before that starts then.
 * Sound pauses while the page is hidden.
 */
export class WebAudio {
  #mixer: Mixer;
  #context: AudioContext | null;
  #output: WebAudioOutput | null = null;
  #onEvent: (event: AudioEvent) => void;
  #dispose: (() => void)[] = [];

  constructor(options: WebAudioOptions) {
    this.#mixer = new Mixer(options.config);
    this.#onEvent = options.onEvent ?? (() => {});
    this.#context = options.output?.context ?? createContext();
    if (this.#context !== null) {
      const load = async (path: string) => {
        const response = await fetch(options.url(path));
        if (!response.ok) throw new Error(`status ${response.status}`);
        return response.arrayBuffer();
      };
      const destination = options.output?.destination ?? this.#context.destination;
      this.#output = new WebAudioOutput(this.#context, destination, load, (id) => {
        this.#apply(this.#mixer.finished(id));
        this.#report();
      });
      this.#listen(this.#context);
    }
    this.#apply(this.#mixer.buses());
  }

  /** Whether the browser lets sound out by now. */
  get unlocked(): boolean {
    return this.#context?.state === "running";
  }

  /** Whether a voice line is playing. */
  get voicePlaying(): boolean {
    return this.#mixer.voicePlaying;
  }

  /** How far the mouths of the characters whose voices play are open, from 0 to 1. */
  mouths(): Record<string, number> {
    const mouths: Record<string, number> = {};
    for (const { id, character } of this.#mixer.voices) {
      if (character !== null) mouths[character] = this.#output?.level(id) ?? 0;
    }
    return mouths;
  }

  /** Runs commands in order. Sounds that cannot play are logged and passed over. */
  run(commands: readonly AudioCommand[]): void {
    for (const command of commands) this.#apply(this.#mixer.run(command));
    this.#report();
  }

  /** Changes the settings; what plays follows at once. */
  configure(config: AudioBusConfig): void {
    this.#apply(this.#mixer.configure(config));
  }

  /** Loads files ahead of time, such as sound effects, which should be heard at once. */
  preload(paths: readonly string[]): void {
    this.#output?.preload(paths);
  }

  /** Ends every sound and lets go of the sound device. */
  dispose(): void {
    for (const dispose of this.#dispose.splice(0)) dispose();
    this.#output = null;
    void this.#context?.close();
    this.#context = null;
  }

  #apply(ops: readonly Op[]): void {
    for (const op of ops) {
      if (this.#output !== null) this.#output.run(op);
      // Without a sound device every sound ends as it starts.
      else if (op.op === "start") this.#mixer.finished(op.id);
    }
  }

  /** Reports later: whoever ran the command is not done with it yet. */
  #report(): void {
    const events = this.#mixer.takeEvents();
    if (events.length > 0) queueMicrotask(() => events.forEach((event) => this.#onEvent(event)));
  }

  #listen(context: AudioContext): void {
    const shown = page();
    if (shown === null) return;
    const wake = () => {
      if (shown.visibilityState !== "hidden" && context.state !== "running") void context.resume();
    };
    for (const type of GESTURES) {
      shown.addEventListener(type, wake, { capture: true, passive: true });
      this.#dispose.push(() => shown.removeEventListener(type, wake, { capture: true }));
    }
    const show = () => void (shown.visibilityState === "hidden" ? context.suspend() : context.resume());
    shown.addEventListener("visibilitychange", show);
    this.#dispose.push(() => shown.removeEventListener("visibilitychange", show));
  }
}
