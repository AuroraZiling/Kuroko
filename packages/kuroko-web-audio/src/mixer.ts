// The bus state machine: `crates/kuroko-audio/src/mixer.rs` in TypeScript.
// `conformance.json` holds both to the same behavior; change them together.

import type { AudioBusConfig, AudioCommand, AudioEvent, Bus, Op, Repeat } from "./protocol";

/** How long a changed volume setting takes to arrive. */
const SETTING_MS = 50;
/** How long a cut-off voice line takes to fade. */
const VOICE_CUT_MS = 80;
/** How long music takes to duck under a voice. */
const DUCK_MS = 150;
/** How long music takes to come back. */
const UNDUCK_MS = 500;

const BUSES: readonly Bus[] = ["master", "bgm", "bgs", "se", "voice", "interface"];

/** Music or an ambient loop. */
interface Track {
  /** `null` when there is no file, or it could not be played. */
  id: number | null;
  key: string;
  path: string | null;
  volume: number;
  repeat: Repeat;
}

interface Voice {
  id: number;
  key: string;
  character: string | null;
  gain: number;
}

/** The state of the buses: a pure machine from commands to operations. */
export class Mixer {
  #config: AudioBusConfig;
  #lastId = 0;
  #bgm: Track | null = null;
  #bgs = new Map<string, Track>();
  #voice: Voice | null = null;
  #events: AudioEvent[] = [];

  constructor(config: AudioBusConfig) {
    this.#config = config;
  }

  /** Whether a voice line is playing. */
  get voicePlaying(): boolean {
    return this.#voice !== null;
  }

  /** The gain of every bus, for a new output. */
  buses(): Op[] {
    return BUSES.map((bus) => this.#bus(bus, 0));
  }

  /** Runs one command. */
  run(command: AudioCommand): Op[] {
    const ops: Op[] = [];
    switch (command.op) {
      case "play_bgm": {
        const repeat: Repeat = { kind: "loop", start: command.loop_start ?? 0, end: command.loop_end };
        this.#bgm = this.#playTrack("bgm", this.#bgm, command, repeat, ops);
        break;
      }
      case "stop_bgm":
        stopTrack(this.#bgm, command.fade_ms, ops);
        this.#bgm = null;
        break;
      case "play_bgs": {
        const repeat: Repeat = { kind: "loop", start: 0, end: null };
        const old = this.#bgs.get(command.id) ?? null;
        this.#bgs.set(command.id, this.#playTrack("bgs", old, command, repeat, ops));
        break;
      }
      case "stop_bgs":
        if (command.id === null) {
          this.#stopAllBgs(command.fade_ms, ops);
        } else {
          stopTrack(this.#bgs.get(command.id) ?? null, command.fade_ms, ops);
          this.#bgs.delete(command.id);
        }
        break;
      case "play_se":
        if (command.path !== null) ops.push(this.#once("se", command.path, command.volume, command.rate));
        break;
      case "play_interface":
        ops.push(this.#once("interface", command.path, 1, 1));
        break;
      case "play_voice":
        this.#playVoice(command.key, command.path, command.character, command.gain, ops);
        break;
      case "stop_voice":
        this.#stopVoice(command.fade_ms, ops);
        break;
      case "stop_all":
        stopTrack(this.#bgm, command.fade_ms, ops);
        this.#bgm = null;
        this.#stopAllBgs(command.fade_ms, ops);
        this.#stopVoice(command.fade_ms, ops);
        break;
      case "advance":
        if (this.#config.interrupt_voice) this.#stopVoice(VOICE_CUT_MS, ops);
        break;
    }
    return ops;
  }

  /** Changes the settings; what plays follows at once. */
  configure(config: AudioBusConfig): Op[] {
    const before = this.#config;
    this.#config = config;
    const ducked = this.voicePlaying;
    const ops = BUSES.filter((bus) => busGain(before, bus, ducked) !== busGain(config, bus, ducked)).map((bus) =>
      this.#bus(bus, SETTING_MS),
    );
    const voice = this.#voice;
    if (voice !== null) {
      const gain = characterGain(config, voice.character);
      if (gain !== characterGain(before, voice.character)) {
        ops.push({ op: "gain", id: voice.id, gain: voice.gain * gain, ramp_ms: SETTING_MS });
      }
    }
    return ops;
  }

  /** A sound came to its end, or could not be started. */
  finished(id: number): Op[] {
    if (this.#voice?.id === id) {
      this.#events.push({ type: "voice_ended", key: this.#voice.key });
      this.#voice = null;
      return this.#duck(UNDUCK_MS);
    }
    if (this.#bgm?.id === id) this.#bgm.id = null;
    for (const track of this.#bgs.values()) {
      if (track.id === id) track.id = null;
    }
    return [];
  }

  /** What happened since the last call. */
  takeEvents(): AudioEvent[] {
    const events = this.#events;
    this.#events = [];
    return events;
  }

  #nextId(): number {
    this.#lastId += 1;
    return this.#lastId;
  }

  /** Starts a sound that plays once, over the others. */
  #once(bus: Bus, path: string, gain: number, rate: number): Op {
    return { op: "start", id: this.#nextId(), bus, path, gain, fade_ms: 0, rate, repeat: { kind: "once" } };
  }

  /** Crossfades from `old` to the track of `command`. One that already plays goes on; only its volume changes. */
  #playTrack(
    bus: Bus,
    old: Track | null,
    command: { key: string; path: string | null; fade_ms: number; volume: number },
    repeat: Repeat,
    ops: Op[],
  ): Track {
    const { key, path, volume } = command;
    if (old !== null && old.id !== null && old.key === key && old.path === path && sameRepeat(old.repeat, repeat)) {
      if (old.volume !== volume) ops.push({ op: "gain", id: old.id, gain: volume, ramp_ms: command.fade_ms });
      return { ...old, volume };
    }
    stopTrack(old, command.fade_ms, ops);
    let id: number | null = null;
    if (path !== null) {
      id = this.#nextId();
      ops.push({ op: "start", id, bus, path, gain: volume, fade_ms: command.fade_ms, rate: 1, repeat });
    }
    return { id, key, path, volume, repeat };
  }

  #stopAllBgs(fade_ms: number, ops: Op[]): void {
    // In the order of their names, as Rust's map has them.
    const names = [...this.#bgs.keys()].sort();
    for (const name of names) stopTrack(this.#bgs.get(name) ?? null, fade_ms, ops);
    this.#bgs.clear();
  }

  #playVoice(key: string, path: string | null, character: string | null, gain: number, ops: Op[]): void {
    const old = this.#voice;
    this.#voice = null;
    if (old !== null) ops.push({ op: "stop", id: old.id, fade_ms: VOICE_CUT_MS });
    const own = gain * characterGain(this.#config, character);
    const audible = own * amplitude(this.#config.voice) * amplitude(this.#config.master) > 0;
    if (path !== null && audible) {
      const id = this.#nextId();
      ops.push({ op: "start", id, bus: "voice", path, gain: own, fade_ms: 0, rate: 1, repeat: { kind: "once" } });
      this.#voice = { id, key, character, gain };
      if (old === null) ops.push(...this.#duck(DUCK_MS));
    } else {
      this.#events.push({ type: "voice_ended", key });
      if (old !== null) ops.push(...this.#duck(UNDUCK_MS));
    }
  }

  #stopVoice(fade_ms: number, ops: Op[]): void {
    if (this.#voice === null) return;
    ops.push({ op: "stop", id: this.#voice.id, fade_ms });
    this.#voice = null;
    ops.push(...this.#duck(UNDUCK_MS));
  }

  /** Music and ambience, as loud as they are now that a voice plays or not. */
  #duck(ramp_ms: number): Op[] {
    return duckGain(this.#config) === 1 ? [] : [this.#bus("bgm", ramp_ms), this.#bus("bgs", ramp_ms)];
  }

  #bus(bus: Bus, ramp_ms: number): Op {
    return { op: "bus", bus, gain: busGain(this.#config, bus, this.voicePlaying), ramp_ms };
  }
}

function stopTrack(track: Track | null, fade_ms: number, ops: Op[]): void {
  if (track !== null && track.id !== null) ops.push({ op: "stop", id: track.id, fade_ms });
}

function sameRepeat(a: Repeat, b: Repeat): boolean {
  return a.kind === "loop" && b.kind === "loop" && a.start === b.start && a.end === b.end;
}

/** The amplitude of a slider position: loudness is heard on a curve. */
function amplitude(slider: number): number {
  const position = Math.min(Math.max(slider, 0), 1);
  return position * position;
}

function characterGain(config: AudioBusConfig, id: string | null): number {
  const setting = id === null ? undefined : config.characters[id];
  if (setting === undefined) return 1;
  return setting.muted ? 0 : amplitude(setting.volume);
}

/** What ducking multiplies music and ambience by. */
function duckGain(config: AudioBusConfig): number {
  return 10 ** (Math.min(config.ducking_db, 0) / 20);
}

function busGain(config: AudioBusConfig, bus: Bus, ducked: boolean): number {
  const duck = ducked && (bus === "bgm" || bus === "bgs") ? duckGain(config) : 1;
  return amplitude(config[bus]) * duck;
}
