// The parts of the Web Audio API and the DOM this package uses. NSH's types
// describe no browser globals, because apps run where there is none.

export interface AudioParam {
  value: number;
  setValueAtTime(value: number, time: number): AudioParam;
  linearRampToValueAtTime(value: number, time: number): AudioParam;
  exponentialRampToValueAtTime(value: number, time: number): AudioParam;
  cancelScheduledValues(time: number): AudioParam;
}

export interface AudioNode {
  connect(to: AudioNode): AudioNode;
  disconnect(): void;
}

export interface GainNode extends AudioNode {
  readonly gain: AudioParam;
  channelCount: number;
  channelCountMode: "max" | "clamped-max" | "explicit";
}

export interface BiquadFilterNode extends AudioNode {
  type: "lowpass";
  readonly frequency: AudioParam;
  readonly Q: AudioParam;
}

export interface StereoPannerNode extends AudioNode {
  readonly pan: AudioParam;
}

export interface AnalyserNode extends AudioNode {
  fftSize: number;
  getFloatTimeDomainData(samples: Float32Array): void;
}

export interface AudioBuffer {
  readonly duration: number;
  readonly length: number;
  readonly numberOfChannels: number;
}

export interface AudioBufferSourceNode extends AudioNode {
  buffer: AudioBuffer | null;
  loop: boolean;
  loopStart: number;
  loopEnd: number;
  readonly playbackRate: AudioParam;
  onended: (() => void) | null;
  start(when?: number): void;
  stop(when?: number): void;
}

export interface AudioContext {
  readonly currentTime: number;
  readonly destination: AudioNode;
  readonly state: "suspended" | "running" | "closed" | "interrupted";
  createGain(): GainNode;
  createBiquadFilter(): BiquadFilterNode;
  createStereoPanner(): StereoPannerNode;
  createAnalyser(): AnalyserNode;
  createBufferSource(): AudioBufferSourceNode;
  decodeAudioData(data: ArrayBuffer): Promise<AudioBuffer>;
  resume(): Promise<void>;
  suspend(): Promise<void>;
  close(): Promise<void>;
}

interface EventTarget {
  addEventListener(type: string, listener: () => void, options?: { capture?: boolean; passive?: boolean }): void;
  removeEventListener(type: string, listener: () => void, options?: { capture?: boolean }): void;
}

/** The page the player sees. */
export type Page = EventTarget & { readonly visibilityState: string };

interface Browser {
  AudioContext?: new () => AudioContext;
  webkitAudioContext?: new () => AudioContext;
  document?: Page;
  parent?: { document?: Page };
}

/** A new audio context, or `null` where there is no Web Audio. */
export function createContext(): AudioContext | null {
  const browser = globalThis as unknown as Browser;
  const Context = browser.AudioContext ?? browser.webkitAudioContext;
  return Context ? new Context() : null;
}

/** The page the player sees: NSH runs apps in a hidden frame of it, which gets no input. */
export function page(): Page | null {
  const browser = globalThis as unknown as Browser;
  return browser.parent?.document ?? browser.document ?? null;
}
