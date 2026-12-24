// What reads aloud: the voice of a desktop, or the browser's.

import { KurokoSpeech } from "kuroko/runtime";

/** A voice the device has. */
export interface SpokenVoice {
  id: string;
  name: string;
  /** Such as `en-GB`. */
  language: string;
}

/** How a text is said, as `kuroko-speech` takes it. */
export interface Manner {
  /** The language of the text. */
  language: string;
  /** The voice the player prefers; one of another language does not read it. */
  voice: string | null;
  /** As a multiple of what is usual. */
  speed: number;
  volume: number;
}

export interface SpeechSource {
  /** The voices there are; `null` where nothing can speak. */
  open(): Promise<SpokenVoice[] | null>;
  /** Says a text at once and cuts what is being said, until that text ends or is cut. */
  say(text: string, manner: Manner): Promise<void>;
  stop(): void;
}

/** The voice of a desktop. */
export function nativeSpeech(): SpeechSource {
  const speech = KurokoSpeech.make();
  return {
    open: async () => (await speech.open()) as SpokenVoice[] | null,
    say: (text, manner) => speech.say(text, manner),
    stop: () => speech.stop(),
  };
}

interface WebVoice {
  voiceURI: string;
  name: string;
  lang: string;
}

interface Utterance {
  lang: string;
  voice: WebVoice | null;
  rate: number;
  volume: number;
  onend: (() => void) | null;
  onerror: (() => void) | null;
}

/** The part of the page's window this uses: NSH runs apps in a hidden frame of it, which nobody ever clicked, and which stays silent. */
interface PageWindow {
  speechSynthesis?: {
    getVoices(): WebVoice[];
    speak(utterance: Utterance): void;
    cancel(): void;
    addEventListener(type: "voiceschanged", listener: () => void, options: { once: boolean }): void;
  };
  SpeechSynthesisUtterance: new (text: string) => Utterance;
}

/** How long a browser may take to find its voices. */
const FINDS_MS = 1500;

/** Whether two languages are one, wherever they are spoken. */
export const sameLanguage = (a: string, b: string): boolean => a.split(/[-_]/)[0]!.toLowerCase() === b.split(/[-_]/)[0]!.toLowerCase();

/** The voice of a browser. */
export function webSpeech(): SpeechSource {
  const shown = globalThis as unknown as PageWindow & { parent?: PageWindow };
  const page = shown.parent ?? shown;
  const synthesis = page.speechSynthesis;
  // A browser lets go of an utterance nobody holds, and never says that it ended.
  let saying: Utterance | null = null;
  return {
    async open() {
      if (synthesis === undefined) return null;
      if (synthesis.getVoices().length === 0) {
        await new Promise<void>((found) => {
          synthesis.addEventListener("voiceschanged", () => found(), { once: true });
          setTimeout(found, FINDS_MS);
        });
      }
      const voices = synthesis.getVoices().map(({ voiceURI, name, lang }) => ({ id: voiceURI, name, language: lang }));
      return voices.length > 0 ? voices : null;
    },
    say(text, { language, voice, speed, volume }) {
      if (synthesis === undefined) return Promise.resolve();
      return new Promise((over) => {
        const utterance = new page.SpeechSynthesisUtterance(text);
        const own = synthesis.getVoices().find(({ voiceURI }) => voiceURI === voice);
        utterance.lang = language;
        // Without one the browser takes its own of that language.
        if (own !== undefined && sameLanguage(own.lang, language)) utterance.voice = own;
        utterance.rate = speed;
        utterance.volume = volume;
        utterance.onend = utterance.onerror = () => {
          if (saying === utterance) saying = null;
          over();
        };
        synthesis.cancel();
        saying = utterance;
        synthesis.speak(utterance);
      });
    },
    stop: () => synthesis?.cancel(),
  };
}
