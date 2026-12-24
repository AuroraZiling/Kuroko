// The bus state machine: `crates/kuroko-audio/src/mixer.rs` in TypeScript.
// `conformance.json` holds both to the same behavior; change them together.

import type { AudioBusConfig, AudioCommand, AudioEvent, Bus, Op, Repeat, Tone } from "./protocol";

/** How long a changed volume setting takes to arrive. */
const SETTING_MS = 50;
/** How long a cut-off voice line takes to fade. */
const VOICE_CUT_MS = 80;
/** How long music takes to duck under a voice. */
const DUCK_MS = 150;
/** How long music takes to come back. */
const UNDUCK_MS = 500;

const BUSES: readonly Bus[] = ["master", "bgm", "bgs", "se", "voice", "interface"];

/** What a track plays. */
interface Piece {
  key: string;
  path: string | null;
  repeat: Repeat;
}

/** Music, an ambient loop, or a sound effect that repeats. */
interface Track {
  /** `null` when there is no file, or it could not be played. */
  id: number | null;
  piece: Piece;
  volume: number;
  rate: number;
  tone: Tone;
  /** What follows. */
  next: { id: number | null; piece: Piece } | null;
  /** The key of what came before, if this followed. */
  after: string | null;
}

interface Voice {
  id: number;
  key: string;
  character: string | null;
  gain: number;
  /** Whether it began at the beat the story is at. */
  fresh: boolean;
}

const ALL: Repeat = { kind: "loop", start: 0, end: null };
const ONCE: Repeat = { kind: "once" };

/** The state of the buses: a pure machine from commands to operations. */
export class Mixer {
  #config: AudioBusConfig;
  #lastId = 0;
  #bgm: Track | null = null;
  #bgs = new Map<string, Track>();
  /** The sound effects that repeat. */
  #se = new Map<string, Track>();
  #voices: Voice[] = [];
  #events: AudioEvent[] = [];

  constructor(config: AudioBusConfig) {
    this.#config = config;
  }

  /** Whether a voice line is playing. */
  get voicePlaying(): boolean {
    return this.#voices.length > 0;
  }

  /** The voice lines that play, and whose they are. */
  get voices(): readonly { id: number; character: string | null }[] {
    return this.#voices;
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
        const { next } = command;
        const track = trackOf(command, next ? ONCE : repeat);
        if (next) track.next = { id: null, piece: { ...next, repeat } };
        this.#bgm = this.#playTrack("bgm", this.#bgm, track, command.fade_ms, ops);
        break;
      }
      case "stop_bgm":
        stopTrack(this.#bgm, command.fade_ms, ops);
        this.#bgm = null;
        break;
      case "play_bgs": {
        const old = this.#bgs.get(command.id) ?? null;
        this.#bgs.set(command.id, this.#playTrack("bgs", old, trackOf(command, ALL), command.fade_ms, ops));
        break;
      }
      case "stop_bgs":
        if (command.id === null) {
          stopAll(this.#bgs, command.fade_ms, ops);
        } else {
          stopTrack(this.#bgs.get(command.id) ?? null, command.fade_ms, ops);
          this.#bgs.delete(command.id);
        }
        break;
      case "play_se":
        if (command.repeat !== undefined) {
          const track = trackOf(command, ALL);
          const old = this.#se.get(command.key) ?? null;
          this.#se.set(command.key, this.#playTrack("se", old, track, command.repeat, ops));
        } else if (command.path !== null) {
          ops.push(this.#once("se", command.path, command.volume, command.rate, command.tone));
        }
        break;
      case "stop_se":
        if (command.key === null) {
          stopAll(this.#se, command.fade_ms, ops);
        } else {
          stopTrack(this.#se.get(command.key) ?? null, command.fade_ms, ops);
          this.#se.delete(command.key);
        }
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
        stopAll(this.#bgs, command.fade_ms, ops);
        stopAll(this.#se, command.fade_ms, ops);
        this.#stopVoice(command.fade_ms, ops);
        break;
      case "advance":
        if (this.#config.interrupt_voice) this.#stopVoice(VOICE_CUT_MS, ops);
        for (const voice of this.#voices) voice.fresh = false;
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
    for (const voice of this.#voices) {
      const gain = characterGain(config, voice.character);
      if (gain !== characterGain(before, voice.character)) {
        ops.push({ op: "gain", id: voice.id, gain: voice.gain * gain, ramp_ms: SETTING_MS });
      }
    }
    return ops;
  }

  /** A sound came to its end, or could not be started. */
  finished(id: number): Op[] {
    const voice = this.#voices.find((voice) => voice.id === id);
    if (voice !== undefined) {
      this.#voices = this.#voices.filter((other) => other !== voice);
      this.#events.push({ type: "voice_ended", key: voice.key });
      return this.voicePlaying ? [] : this.#duck(UNDUCK_MS);
    }
    for (const track of [this.#bgm, ...this.#bgs.values(), ...this.#se.values()]) {
      if (track?.id === id) follow(track);
      else if (track?.next?.id === id) track.next.id = null;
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
  #once(bus: Bus, path: string, gain: number, rate: number, tone: Tone = {}): Op {
    return { op: "start", id: this.#nextId(), bus, path, gain, fade_ms: 0, rate, repeat: ONCE, ...toned(tone) };
  }

  /** Crossfades from `old` to `track`. One that already plays goes on; only its volume, its tone and what follows change. */
  #playTrack(bus: Bus, old: Track | null, track: Track, fade_ms: number, ops: Op[]): Track {
    const { volume, tone, piece, next } = track;
    if (old !== null && followed(old, track)) {
      change(old, track, old.id, fade_ms, ops);
      return { ...old, volume, tone };
    }
    let queued: number | null = null;
    if (old !== null && old.id !== null && isPlaying(old, track)) {
      track.id = old.id;
      change(old, track, old.id, fade_ms, ops);
      const before = old.next;
      if (before !== null && before.id !== null) {
        if (next !== null && samePiece(before.piece, next.piece)) {
          change(old, track, before.id, fade_ms, ops);
          queued = before.id;
        } else {
          ops.push({ op: "stop", id: before.id, fade_ms: 0 });
        }
      }
      if (!sameRepeat(old.piece.repeat, piece.repeat)) ops.push({ op: "repeat", id: old.id, repeat: piece.repeat });
    } else {
      stopTrack(old, fade_ms, ops);
      track.id = this.#start(bus, track, piece, fade_ms, null, ops);
    }
    if (next !== null) {
      next.id = queued ?? this.#start(bus, track, next.piece, track.id === null ? fade_ms : 0, track.id, ops);
    }
    // Without a first piece the one that follows is on already.
    if (track.id === null) follow(track);
    return track;
  }

  /** Starts a piece of `track`, if it has a file. */
  #start(bus: Bus, track: Track, piece: Piece, fade_ms: number, after: number | null, ops: Op[]): number | null {
    const { path, repeat } = piece;
    if (path === null) return null;
    const id = this.#nextId();
    const queued = after === null ? {} : { after };
    const { volume: gain, rate, tone } = track;
    ops.push({ op: "start", id, bus, path, gain, fade_ms, rate, repeat, ...toned(tone), ...queued });
    return id;
  }

  #playVoice(key: string, path: string | null, character: string | null, gain: number, ops: Op[]): void {
    // Those who speak at the same beat are heard together.
    const ducked = this.voicePlaying;
    this.#voices = this.#voices.filter((voice) => {
      const stays = voice.fresh && voice.character !== character;
      if (!stays) ops.push({ op: "stop", id: voice.id, fade_ms: VOICE_CUT_MS });
      return stays;
    });
    const own = gain * characterGain(this.#config, character);
    const audible = own * amplitude(this.#config.voice) * amplitude(this.#config.master) > 0;
    if (path !== null && audible) {
      const id = this.#nextId();
      ops.push({ op: "start", id, bus: "voice", path, gain: own, fade_ms: 0, rate: 1, repeat: ONCE });
      this.#voices.push({ id, key, character, gain, fresh: true });
      if (!ducked) ops.push(...this.#duck(DUCK_MS));
    } else {
      this.#events.push({ type: "voice_ended", key });
      if (ducked && !this.voicePlaying) ops.push(...this.#duck(UNDUCK_MS));
    }
  }

  #stopVoice(fade_ms: number, ops: Op[]): void {
    if (!this.voicePlaying) return;
    for (const { id } of this.#voices) ops.push({ op: "stop", id, fade_ms });
    this.#voices = [];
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

function trackOf(
  command: { key: string; path: string | null; volume: number; rate?: number; tone?: Tone },
  repeat: Repeat,
): Track {
  const { key, path, volume, rate = 1, tone = {} } = command;
  return { id: null, piece: { key, path, repeat }, volume, rate, tone, next: null, after: null };
}

/** Goes on to what follows, if anything does. */
function follow(track: Track): void {
  const { next, piece } = track;
  track.id = next?.id ?? null;
  if (next === null) return;
  track.next = null;
  track.piece = next.piece;
  track.after = piece.key;
}

/** Whether `old` already is what `track` asks for, or on its way there. */
function isPlaying(old: Track, track: Track): boolean {
  const [ours, theirs] = [old.piece, track.piece];
  const queued = old.next !== null || track.next !== null;
  return (
    old.id !== null &&
    old.rate === track.rate &&
    ours.key === theirs.key &&
    ours.path === theirs.path &&
    (queued || sameRepeat(ours.repeat, theirs.repeat))
  );
}

/** Whether `old` is what follows in `track`, whose first piece is over. */
function followed(old: Track, track: Track): boolean {
  const next = track.next;
  return old.id !== null && old.after === track.piece.key && next !== null && samePiece(next.piece, old.piece);
}

/** Makes the sound `id` as loud and as dull as `track` is. */
function change(old: Track, track: Track, id: number | null, ramp_ms: number, ops: Op[]): void {
  if (id === null) return;
  if (old.volume !== track.volume) ops.push({ op: "gain", id, gain: track.volume, ramp_ms });
  if (!sameTone(old.tone, track.tone)) ops.push({ op: "tone", id, tone: track.tone, ramp_ms });
}

function stopTrack(track: Track | null, fade_ms: number, ops: Op[]): void {
  // What follows first: it is not to start as the other one ends.
  for (const id of [track?.next?.id, track?.id]) {
    if (id !== null && id !== undefined) ops.push({ op: "stop", id, fade_ms });
  }
}

function stopAll(tracks: Map<string, Track>, fade_ms: number, ops: Op[]): void {
  // In the order of their names, as Rust's map has them.
  for (const name of [...tracks.keys()].sort()) stopTrack(tracks.get(name) ?? null, fade_ms, ops);
  tracks.clear();
}

function samePiece(a: Piece, b: Piece): boolean {
  return a.key === b.key && a.path === b.path && sameRepeat(a.repeat, b.repeat);
}

function sameRepeat(a: Repeat, b: Repeat): boolean {
  if (a.kind === "once" || b.kind === "once") return a.kind === b.kind;
  return a.start === b.start && a.end === b.end;
}

function sameTone(a: Tone, b: Tone): boolean {
  return (a.pan ?? null) === (b.pan ?? null) && (a.lowpass ?? null) === (b.lowpass ?? null);
}

/** The tone of a sound that has one. */
function toned(tone: Tone): { tone?: Tone } {
  return sameTone(tone, {}) ? {} : { tone };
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
