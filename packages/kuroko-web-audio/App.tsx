// Checks the package in a real browser: `nsh run --target web`, then press the
// button. Every scene plays quiet, steady signals and measures what comes out.
import { mount, Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { type AudioBusConfig, type AudioCommand, WebAudio } from "./src/index";
import type { AudioContext, AudioNode } from "./src/webaudio";

interface Analyser extends AudioNode {
  fftSize: number;
  getFloatTimeDomainData(samples: Float32Array): void;
}

interface Result {
  name: string;
  passed: boolean;
  detail: string;
}

const RATE = 48000;
const CONFIG: AudioBusConfig = {
  master: 1,
  bgm: 1,
  bgs: 1,
  se: 1,
  voice: 1,
  interface: 1,
  ducking_db: -20,
  interrupt_voice: true,
  characters: {},
};

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/** A 16-bit mono WAV file as a URL. */
function wav(seconds: number, sample: (time: number) => number): string {
  const count = Math.round(seconds * RATE);
  const bytes = new Uint8Array(44 + count * 2);
  const view = new DataView(bytes.buffer);
  const text = (at: number, value: string) => [...value].forEach((c, i) => view.setUint8(at + i, c.charCodeAt(0)));
  text(0, "RIFF");
  view.setUint32(4, 36 + count * 2, true);
  text(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, RATE, true);
  view.setUint32(28, RATE * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  text(36, "data");
  view.setUint32(40, count * 2, true);
  for (let i = 0; i < count; i++) view.setInt16(44 + i * 2, Math.round(sample(i / RATE) * 32767), true);
  let binary = "";
  for (let i = 0; i < bytes.length; i += 4096) binary += String.fromCharCode(...bytes.subarray(i, i + 4096));
  return `data:audio/wav;base64,${btoa(binary)}`;
}

/** Steady levels, so that a sample of the output is the gain. Too low and slow to hear. */
const FILES: Record<string, string> = {
  a: wav(1, () => 0.1),
  b: wav(1, () => 0.1),
  silence: wav(0.4, () => 0),
  // 0.02 once, then 0.06 and 0.1 in turns.
  steps: wav(1, (time) => (time < 0.2 ? 0.02 : time < 0.4 ? 0.06 : time < 0.6 ? 0.1 : 0.3)),
};

const bgm = (key: string, fade_ms: number, loop: [number, number] | null = null): AudioCommand => ({
  op: "play_bgm",
  key,
  path: key,
  fade_ms,
  volume: 1,
  loop_start: loop?.[0] ?? null,
  loop_end: loop?.[1] ?? null,
});
const voice = (key: string): AudioCommand => ({ op: "play_voice", key, path: key, character: null, gain: 1 });

/** Runs every scene; calls `report` after each. */
async function check(report: (result: Result) => void): Promise<void> {
  const Context = (globalThis as unknown as { AudioContext: new () => AudioContext }).AudioContext;
  const context = new Context();
  await context.resume();
  const analyser = (context as unknown as { createAnalyser(): Analyser }).createAnalyser();
  analyser.fftSize = 32;
  analyser.connect(context.destination);
  const samples = new Float32Array(32);
  const level = () => {
    analyser.getFloatTimeDomainData(samples);
    return samples[31]!;
  };
  /** The levels of the next `ms`, with their times. */
  const record = async (ms: number) => {
    const levels: { ms: number; level: number }[] = [];
    const start = context.currentTime;
    for (let now = 0; now < ms; now = (context.currentTime - start) * 1000) {
      levels.push({ ms: now, level: level() });
      await sleep(4);
    }
    return levels;
  };
  const ended: string[] = [];
  const player = () =>
    new WebAudio({
      config: CONFIG,
      url: (path) => FILES[path] ?? "data:,",
      output: { context, destination: analyser },
      onEvent: (event) => ended.push(event.key),
    });
  const near = (value: number, expected: number, by = 0.008) => Math.abs(value - expected) <= by;
  const show = (value: number) => value.toFixed(3);

  let audio = player();
  audio.preload(Object.keys(FILES));
  await sleep(200);

  audio.run([bgm("a", 0)]);
  await sleep(200);
  audio.run([bgm("b", 500)]);
  const cross = (await record(700)).map((at) => at.level);
  const [low, high] = [Math.min(...cross), Math.max(...cross)];
  report({ name: "Crossfade", passed: near(low, 0.1, 0.012) && near(high, 0.1, 0.012), detail: `level ${show(low)} to ${show(high)}, expected 0.100` });

  audio.run([voice("silence")]);
  await sleep(300);
  const ducked = level();
  await sleep(900);
  const back = level();
  report({ name: "Ducking", passed: near(ducked, 0.01) && near(back, 0.1), detail: `level ${show(ducked)} under a voice, ${show(back)} after it` });
  report({ name: "Voice end", passed: ended.join() === "silence", detail: `reported: ${ended.join() || "nothing"}` });

  audio.run([{ op: "stop_all", fade_ms: 200 }]);
  await sleep(300);
  report({ name: "Stop", passed: near(level(), 0, 0.001), detail: `level ${show(level())}` });

  audio.run([bgm("steps", 0, [0.2, 0.6])]);
  const steps = await record(1900);
  const heard = steps.map((at) => at.level);
  // After the intro, each level lasts 0.2 s, and what follows the loop's end is never heard.
  const intro = steps.filter((at) => at.ms > 400 && near(at.level, 0.02, 0.005)).length;
  const share = heard.filter((at) => near(at, 0.06, 0.005)).length / heard.filter((at) => at > 0.05).length;
  const passed = near(Math.max(...heard), 0.1) && intro === 0 && near(share, 0.5, 0.12);
  report({ name: "Loop region", passed, detail: `highest level ${show(Math.max(...heard))}, ${Math.round(share * 100)} % at the first half` });

  audio.run([{ op: "stop_all", fade_ms: 0 }, voice("missing")]);
  await sleep(300);
  report({ name: "Missing file", passed: ended.at(-1) === "missing", detail: `reported: ${ended.at(-1)}` });
  audio.dispose();
}

function App() {
  const results = signal<Result[]>([]);
  const running = signal(false);
  const start = async () => {
    running.set(true);
    results.set([]);
    await check((result) => results.update((all) => [...all, result]));
    running.set(false);
  };
  return (
    <Scroll class="flex-1 bg-background" contentClass="p-6 gap-4">
      <Text class="text-xl font-semibold text-foreground">Kuroko web audio</Text>
      <Button
        disabled={running()}
        onPress={start}
        class="self-start rounded-(--radius) bg-primary px-4 py-2 active:opacity-90 disabled:opacity-50"
      >
        <Text class="text-primary-foreground">{running() ? "Checking" : "Check sound"}</Text>
      </Button>
      <Each of={results()} key={(result) => result.name}>
        {(result) => (
          <View class="flex-row gap-3">
            <Text class="w-28 font-medium text-foreground">{result().name}</Text>
            <If when={result().passed} else={<Text class="w-16 text-destructive">failed</Text>}>
              <Text class="w-16 text-foreground">passed</Text>
            </If>
            <Text class="flex-1 text-muted-foreground">{result().detail}</Text>
          </View>
        )}
      </Each>
    </Scroll>
  );
}

mount(() => <App />);
