// Holds the mixer to the cases `kuroko-audio` writes and is tested with.
import { expect, test } from "nsh/test";
import cases from "../conformance.json";
import { type AudioBusConfig, type AudioCommand, type AudioEvent, Mixer, type Op } from "../src/index";

interface Case {
  name: string;
  config: AudioBusConfig;
  buses: Op[];
  steps: { run?: AudioCommand; configure?: AudioBusConfig; finished?: number; ops: Op[]; events: AudioEvent[] }[];
}

/** Powers may differ in their last digit between Rust and JavaScript. */
function rounded(ops: readonly Op[]): Op[] {
  return ops.map((op) => ("gain" in op ? { ...op, gain: Math.round(op.gain * 1e9) / 1e9 } : op));
}

for (const { name, config, buses, steps } of cases as unknown as Case[]) {
  test(name, () => {
    const mixer = new Mixer(config);
    expect(rounded(mixer.buses())).toEqual(rounded(buses));
    for (const step of steps) {
      let ops: Op[] = [];
      if (step.run) ops = mixer.run(step.run);
      if (step.configure) ops = mixer.configure(step.configure);
      if (step.finished) ops = mixer.finished(step.finished);
      expect(rounded(ops)).toEqual(rounded(step.ops));
      expect(mixer.takeEvents()).toEqual(step.events);
    }
  });
}
