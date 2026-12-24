// Runs the mixer's operations with the Web Audio API.

import type { Bus, Op, Repeat, StartOp } from "./protocol";
import type { AudioBuffer, AudioBufferSourceNode, AudioContext, AudioNode, GainNode } from "./webaudio";

/** How many bytes of decoded sound are kept for the next time. */
const CACHE_BYTES = 96 * 1024 * 1024;

interface Sound {
  bus: Bus;
  ramp: Ramp;
  /** `null` while the file loads. */
  source: AudioBufferSourceNode | null;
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
      case "start":
        // Effects asked for before the browser lets sound out would all play at once when it does.
        if ((op.bus !== "se" && op.bus !== "interface") || this.#context.state === "running") void this.#start(op);
        break;
      case "stop":
        this.#stop(op.id, op.fade_ms);
        break;
      case "gain":
        this.#sounds.get(op.id)?.ramp.to(op.gain, op.ramp_ms);
        break;
      case "bus":
        this.#buses[op.bus].to(op.gain, op.ramp_ms);
        break;
    }
  }

  /** Loads and decodes files ahead of time. Faulty ones are reported when they are to play. */
  preload(paths: readonly string[]): void {
    for (const path of paths) this.#buffer(path).catch(() => {});
  }

  async #start(op: StartOp): Promise<void> {
    const sound: Sound = { bus: op.bus, ramp: new Ramp(this.#context, op.fade_ms > 0 ? 0 : op.gain), source: null };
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
    repeat(source, op.repeat, buffer.duration);
    source.connect(sound.ramp.node);
    sound.ramp.node.connect(this.#buses[op.bus].node);
    source.onended = () => {
      sound.ramp.node.disconnect();
      if (this.#sounds.delete(op.id)) this.#finished(op.id);
    };
    sound.source = source;
    // The gain may have been changed while the file was loading; the fade starts with the sound.
    if (op.fade_ms > 0) sound.ramp.to(sound.ramp.goal || op.gain, op.fade_ms);
    source.start();
  }

  #stop(id: number, fade_ms: number): void {
    const sound = this.#sounds.get(id);
    if (sound === undefined) return;
    // From here on its end is no news.
    this.#sounds.delete(id);
    sound.ramp.to(0, fade_ms);
    sound.source?.stop(this.#context.currentTime + fade_ms / 1000);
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
  if (repeat.kind === "once") return;
  source.loop = true;
  const end = Math.min(repeat.end ?? duration, duration);
  if (repeat.start < end) {
    source.loopStart = repeat.start;
    source.loopEnd = end;
  } else {
    console.warn("a loop starts after its end, so all of the sound repeats");
  }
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
