import { type AudioBusConfig, type AudioCommand, WebAudio } from "kuroko-web-audio";

import type { Session } from "./protocol";

/** Plays what the runtime asks for. */
export interface Sound {
  run(commands: readonly AudioCommand[]): void;
  configure(config: AudioBusConfig): void;
  /** Loads sounds the next beats use. */
  preload(paths: readonly string[]): void;
  /** Resolves once no voice line plays. */
  voiceEnd(): Promise<void>;
  /** How far the mouths of the characters whose voices play are open, from 0 to 1, by their ids. */
  mouths(): Record<string, number>;
  dispose(): void;
}

/** The runtime plays its sound itself, and reads the next sounds ahead by itself. */
export function nativeSound(session: Session): Sound {
  return { run() {}, configure() {}, preload() {}, voiceEnd: () => session.voiceEnd(), mouths: () => session.mouths(), dispose() {} };
}

/** The browser plays it. */
export function webSound(session: Session, url: (path: string) => string): Sound {
  let waiting: (() => void)[] = [];
  const settle = () => {
    for (const resolve of waiting.splice(0)) resolve();
  };
  const audio = new WebAudio({
    config: session.audioConfig(),
    url,
    onEvent: () => {
      if (!audio.voicePlaying) settle();
    },
  });
  return {
    run(commands) {
      audio.run(commands);
      // A line that is cut off reports nothing.
      if (!audio.voicePlaying) settle();
    },
    configure: (config) => audio.configure(config),
    preload: (paths) => audio.preload(paths),
    voiceEnd: () => (audio.voicePlaying ? new Promise((resolve) => waiting.push(resolve)) : Promise.resolve()),
    mouths: () => audio.mouths(),
    dispose() {
      audio.dispose();
      settle();
    },
  };
}
