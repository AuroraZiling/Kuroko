// What `kuroko-audio` and this package share: the JSON of the Rust types of
// the same names.

/** Where a sound comes from (-1 is left, 1 is right), and above which frequency nothing is heard. */
export interface Tone {
  pan?: number | null;
  lowpass?: number | null;
}

/** A command of the 4-bus audio layer, as the VM gives them. */
export type AudioCommand =
  | {
      op: "play_bgm";
      key: string;
      path: string | null;
      fade_ms: number;
      volume: number;
      loop_start: number | null;
      loop_end: number | null;
      tone?: Tone;
      /** What follows at its end, without a break. */
      next?: { key: string; path: string | null };
    }
  | { op: "stop_bgm"; fade_ms: number }
  | { op: "play_bgs"; id: string; key: string; path: string | null; fade_ms: number; volume: number; tone?: Tone }
  | { op: "stop_bgs"; id: string | null; fade_ms: number }
  | {
      op: "play_se";
      key: string;
      path: string | null;
      volume: number;
      rate: number;
      tone?: Tone;
      /** The fade of one that repeats until it is stopped. */
      repeat?: number;
    }
  | { op: "stop_se"; key: string | null; fade_ms: number }
  | { op: "play_interface"; path: string }
  | { op: "play_voice"; key: string; path: string | null; character: string | null; gain: number }
  | { op: "stop_voice"; fade_ms: number }
  | { op: "stop_all"; fade_ms: number }
  | { op: "advance" };

/** Volumes (slider positions from 0 to 1) and voice behavior. */
export interface AudioBusConfig {
  master: number;
  bgm: number;
  bgs: number;
  se: number;
  voice: number;
  /** The interface's sounds. */
  interface: number;
  /** How much music and ambience drop while a voice plays, in decibels. */
  ducking_db: number;
  /** Whether advancing cuts the voice line off. */
  interrupt_voice: boolean;
  /** Settings of single characters' voices, by character id. */
  characters: Record<string, { volume: number; muted: boolean }>;
}

/** What the audio layer reports. */
export type AudioEvent = { type: "voice_ended"; key: string };

/** A volume of its own: every sound goes through its bus, then the master. */
export type Bus = "master" | "bgm" | "bgs" | "se" | "voice" | "interface";

/** Whether a sound repeats: from `start` to `end` after the first pass, in seconds. */
export type Repeat = { kind: "once" } | { kind: "loop"; start: number; end: number | null };

/** Starts a sound. */
export interface StartOp {
  op: "start";
  id: number;
  bus: Bus;
  path: string;
  gain: number;
  fade_ms: number;
  rate: number;
  repeat: Repeat;
  tone?: Tone;
  /** The sound at whose end it starts; at once if that one does not play. */
  after?: number;
}

/** What an output does. Gains are amplitudes, and ramps are linear. */
export type Op =
  | StartOp
  | { op: "stop"; id: number; fade_ms: number }
  | { op: "gain"; id: number; gain: number; ramp_ms: number }
  | { op: "tone"; id: number; tone: Tone; ramp_ms: number }
  | { op: "repeat"; id: number; repeat: Repeat }
  | { op: "bus"; bus: Bus; gain: number; ramp_ms: number };
