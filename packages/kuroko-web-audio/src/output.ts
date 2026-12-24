// Runs the mixer's operations with the Web Audio API.

import type { Bus, Op, Repeat, StartOp, Tone } from "./protocol";
import type {
  AnalyserNode,
  AudioBuffer,
  AudioBufferSourceNode,
  AudioContext,
  AudioNode,
  AudioParam,
  GainNode,
} from "./webaudio";

/** How many bytes of decoded sound are kept for the next time. */
const CACHE_BYTES = 96 * 1024 * 1024;
/** Above this nothing is taken away. */
const OPEN = 20000;
/** What a quiet recording is measured against at least. */
const QUIET = 0.02;

interface Sound {
  bus: Bus;
  ramp: Ramp;
  shape: Shape;
  /** `null` while the file loads. */
  source: AudioBufferSourceNode | null;
  /** When it began, or will, in the time of the context. */
  began: number | null;
  /** How long its file is. */
  duration: number;
  repeat: Repeat;
  rate: number;
  /** What starts at its end. */
  next: { op: StartOp; sound: Sound } | null;
  /** How loud a voice is. */
  meter: Meter | null;
}

/** Plays sounds through a graph of one gain per sound, one per bus and a master. */
export class WebAudioOutput {
  #context: AudioContext;
  #load: (path: string) => Promise<ArrayBuffer>;
  #finished: (id: number) => void;
  #buses: Record<Bus, Ramp>;
  #sounds = new Map<number, Sound>();
  #buffers = new Map<string, Promise<AudioBuffer>>();
  /** Sizes of the decoded buffers in `#buffers`, the least recently used first. */
  #sizes = new Map<string, number>();

  /** Sounds go to `destination`. `load` reads a project-relative file; `finished` hears of sounds that ended or could not play. */
  constructor(
    context: AudioContext,
    destination: AudioNode,
    load: (path: string) => Promise<ArrayBuffer>,
    finished: (id: number) => void,
  ) {
    this.#context = context;
    this.#load = load;
    this.#finished = finished;
    const master = new Ramp(context, 1);
    master.node.connect(destination);
    const bus = () => {
      const ramp = new Ramp(context, 1);
      ramp.node.connect(master.node);
      return ramp;
    };
    this.#buses = { master, bgm: bus(), bgs: bus(), se: bus(), voice: bus(), interface: bus() };
  }

  run(op: Op): void {
    switch (op.op) {
      case "start": {
        // Effects asked for before the browser lets sound out would all play at once when it does.
        const passes = op.bus === "interface" || (op.bus === "se" && op.repeat.kind === "once");
        if (!passes || this.#context.state === "running") void this.#start(op);
        break;
      }
      case "stop":
        this.#stop(op.id, op.fade_ms);
        break;
      case "gain":
        this.#sounds.get(op.id)?.ramp.to(op.gain, op.ramp_ms);
        break;
      case "tone":
        this.#sounds.get(op.id)?.shape.to(op.tone, op.ramp_ms);
        break;
      case "repeat": {
        const sound = this.#sounds.get(op.id);
        if (sound === undefined) break;
        this.#rebase(sound);
        sound.repeat = op.repeat;
        if (sound.source !== null) repeat(sound.source, op.repeat, sound.duration);
        this.#queue(sound);
        break;
      }
      case "bus":
        this.#buses[op.bus].to(op.gain, op.ramp_ms);
        break;
    }
  }

  /** How loud a voice line is right now, from 0 for silence to 1 for as loud as it has been. */
  level(id: number): number {
    return this.#sounds.get(id)?.meter?.level() ?? 0;
  }

  /** Loads and decodes files ahead of time. Faulty ones are reported when they are to play. */
  preload(paths: readonly string[]): void {
    for (const path of paths) this.#buffer(path).catch(() => {});
  }

  async #start(op: StartOp): Promise<void> {
    const ramp = new Ramp(this.#context, op.fade_ms > 0 ? 0 : op.gain);
    const sound: Sound = {
      bus: op.bus,
      ramp,
      shape: new Shape(this.#context, ramp.node, op.tone ?? {}),
      source: null,
      began: null,
      duration: 0,
      repeat: op.repeat,
      rate: op.rate,
      next: null,
      meter: null,
    };
    // One that ended before this was asked for has nothing after it.
    const before = op.after === undefined ? undefined : this.#sounds.get(op.after);
    if (before !== undefined) before.next = { op, sound };
    this.#sounds.set(op.id, sound);
    let buffer: AudioBuffer;
    try {
      buffer = await this.#buffer(op.path);
    } catch (error) {
      console.warn(`cannot play ${op.path}: ${error instanceof Error ? error.message : String(error)}`);
      if (this.#sounds.delete(op.id)) this.#finished(op.id);
      return;
    }
    // Stopped while it was loading.
    if (this.#sounds.get(op.id) !== sound) return;
    const source = this.#context.createBufferSource();
    source.buffer = buffer;
    source.playbackRate.value = op.rate;
    sound.duration = buffer.duration;
    repeat(source, sound.repeat, buffer.duration);
    if (op.bus === "voice") {
      sound.meter = new Meter(this.#context);
      source.connect(sound.meter.node);
    }
    sound.shape.from(source);
    sound.ramp.node.connect(this.#buses[op.bus].node);
    source.onended = () => {
      sound.ramp.node.disconnect();
      // What was to follow and was still loading begins as soon as it can.
      const next = sound.next?.sound;
      if (next !== undefined && next.source !== null && next.began === null) this.#begin(next, this.#context.currentTime);
      if (this.#sounds.delete(op.id)) this.#finished(op.id);
    };
    sound.source = source;
    if (before !== undefined && before.next?.sound === sound && [...this.#sounds.values()].includes(before)) {
      this.#queue(before);
      return;
    }
    // The gain may have been changed while the file was loading; the fade starts with the sound.
    if (op.fade_ms > 0) sound.ramp.to(sound.ramp.goal || op.gain, op.fade_ms);
    this.#begin(sound, this.#context.currentTime);
  }

  #begin(sound: Sound, when: number): void {
    sound.began = when;
    sound.source?.start(when);
    this.#queue(sound);
  }

  /** Lets what follows `sound` begin exactly at its end, once that is known. */
  #queue(sound: Sound): void {
    const next = sound.next;
    if (next === null || next.sound.source === null || next.sound.began !== null) return;
    if (sound.source === null || sound.began === null || sound.repeat.kind === "loop") return;
    this.#begin(next.sound, sound.began + sound.duration / sound.rate);
  }

  /** Counts the start of a sound that repeats as if it had come this far without. */
  #rebase(sound: Sound): void {
    if (sound.repeat.kind === "once" || sound.began === null) return;
    const now = this.#context.currentTime;
    const [start, end] = region(sound.repeat, sound.duration);
    let position = (now - sound.began) * sound.rate;
    if (position >= end) position = start + ((position - start) % (end - start));
    sound.began = now - position / sound.rate;
  }

  #stop(id: number, fade_ms: number): void {
    const sound = this.#sounds.get(id);
    if (sound === undefined) return;
    // From here on its end is no news.
    this.#sounds.delete(id);
    for (const other of this.#sounds.values()) if (other.next?.sound === sound) other.next = null;
    sound.next = null;
    sound.ramp.to(0, fade_ms);
    if (sound.source !== null && sound.began !== null) sound.source.stop(this.#context.currentTime + fade_ms / 1000);
  }

  #buffer(path: string): Promise<AudioBuffer> {
    const kept = this.#buffers.get(path);
    if (kept !== undefined) {
      const size = this.#sizes.get(path);
      if (size !== undefined) {
        this.#sizes.delete(path);
        this.#sizes.set(path, size);
      }
      return kept;
    }
    const buffer = this.#load(path).then((data) => this.#context.decodeAudioData(data));
    this.#buffers.set(path, buffer);
    buffer.then(
      (decoded) => this.#keep(path, decoded.length * decoded.numberOfChannels * 4),
      () => this.#buffers.delete(path),
    );
    return buffer;
  }

  /** Lets go of the buffers not used for longest when there are too many. What plays keeps its own. */
  #keep(path: string, size: number): void {
    this.#sizes.set(path, size);
    let total = 0;
    for (const size of this.#sizes.values()) total += size;
    for (const [oldest, size] of this.#sizes) {
      if (total <= CACHE_BYTES || oldest === path) break;
      this.#sizes.delete(oldest);
      this.#buffers.delete(oldest);
      total -= size;
    }
  }
}

function repeat(source: AudioBufferSourceNode, repeat: Repeat, duration: number): void {
  source.loop = repeat.kind === "loop";
  if (repeat.kind === "once") return;
  const [start, end] = region(repeat, duration);
  if (start !== repeat.start) console.warn("a loop starts after its end, so all of the sound repeats");
  source.loopStart = start;
  source.loopEnd = end;
}

/** The part of a sound that repeats, in seconds: all of it if the part asked for is none. */
function region(repeat: { start: number; end: number | null }, duration: number): [number, number] {
  const end = Math.min(repeat.end ?? duration, duration);
  return repeat.start < end ? [repeat.start, end] : [0, duration];
}

/** How loud a voice is, before the volumes. `Meter` in `kuroko-audio` is the same. */
class Meter {
  readonly node: AnalyserNode;
  #samples: Float32Array;
  #peak = QUIET;

  constructor(context: AudioContext) {
    this.node = context.createAnalyser();
    // About 20 ms.
    this.node.fftSize = 1024;
    this.#samples = new Float32Array(1024);
  }

  /** From 0 for silence to 1 for as loud as it has been. */
  level(): number {
    this.node.getFloatTimeDomainData(this.#samples);
    let sum = 0;
    for (const sample of this.#samples) sum += sample * sample;
    const loudness = Math.sqrt(sum / this.#samples.length);
    this.#peak = Math.max(this.#peak, loudness);
    return Math.min(Math.max((loudness / this.#peak - 0.1) / 0.6, 0), 1);
  }
}

/** Where a sound comes from and how dull it is. Most sounds are neither, and go past it. */
class Shape {
  #context: AudioContext;
  #to: AudioNode;
  #source: AudioNode | null = null;
  #nodes: { stereo: GainNode; filter: AudioParam; pan: AudioParam } | null = null;

  constructor(context: AudioContext, to: AudioNode, tone: Tone) {
    this.#context = context;
    this.#to = to;
    if ((tone.pan ?? 0) !== 0 || (tone.lowpass ?? OPEN) < OPEN) this.#make(tone.pan ?? 0, cutoff(tone));
  }

  /** Takes the sound of `source`. */
  from(source: AudioNode): void {
    this.#source = source;
    source.connect(this.#nodes?.stereo ?? this.#to);
  }

  to(tone: Tone, ms: number): void {
    const nodes = this.#nodes ?? this.#make(0, OPEN);
    if (this.#source !== null) {
      this.#source.disconnect();
      this.#source.connect(nodes.stereo);
    }
    const now = this.#context.currentTime;
    for (const [param, goal] of [
      [nodes.pan, tone.pan ?? 0],
      [nodes.filter, cutoff(tone)],
    ] as const) {
      param.cancelScheduledValues(now);
      param.setValueAtTime(ms > 0 ? param.value : goal, now);
      if (ms === 0) continue;
      // Pitch is heard on a curve, sides are not.
      if (param === nodes.filter) param.exponentialRampToValueAtTime(goal, now + ms / 1000);
      else param.linearRampToValueAtTime(goal, now + ms / 1000);
    }
  }

  #make(pan: number, frequency: number): { stereo: GainNode; filter: AudioParam; pan: AudioParam } {
    // Mono becomes stereo first: the middle is as loud as without a panner.
    const stereo = this.#context.createGain();
    stereo.channelCount = 2;
    stereo.channelCountMode = "explicit";
    const filter = this.#context.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.value = frequency;
    // In decibels: as steep as it gets without ringing.
    filter.Q.value = -3.01;
    const panner = this.#context.createStereoPanner();
    panner.pan.value = pan;
    stereo.connect(filter);
    filter.connect(panner);
    panner.connect(this.#to);
    this.#nodes = { stereo, filter: filter.frequency, pan: panner.pan };
    return this.#nodes;
  }
}

function cutoff(tone: Tone): number {
  return Math.min(tone.lowpass ?? OPEN, OPEN);
}

/** A gain node on its way to a goal. It keeps the way itself, because browsers differ in what `gain.value` reads. */
class Ramp {
  readonly node: GainNode;
  #context: AudioContext;
  #from: number;
  #to: number;
  #start = 0;
  #end = 0;

  constructor(context: AudioContext, gain: number) {
    this.#context = context;
    this.node = context.createGain();
    this.node.gain.value = gain;
    this.#from = gain;
    this.#to = gain;
  }

  /** Where it is going. */
  get goal(): number {
    return this.#to;
  }

  /** Moves to `gain` within `ms`, from wherever it is. */
  to(gain: number, ms: number): void {
    const now = this.#context.currentTime;
    const param = this.node.gain;
    this.#from = this.#at(now);
    this.#to = gain;
    this.#start = now;
    this.#end = now + ms / 1000;
    param.cancelScheduledValues(now);
    param.setValueAtTime(ms > 0 ? this.#from : gain, now);
    if (ms > 0) param.linearRampToValueAtTime(gain, this.#end);
  }

  #at(time: number): number {
    if (time >= this.#end) return this.#to;
    const way = (time - this.#start) / (this.#end - this.#start);
    return this.#from + (this.#to - this.#from) * way;
  }
}
