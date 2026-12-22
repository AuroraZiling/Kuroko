import { type AnimatedValue, createAnimatedValue, type JSX, reduceMotion, ShaderEffect, shadersAvailable, signal, untracked, View } from "nsh";

import type { StageCue, StageSnapshot } from "../runtime/protocol";
import { EFFECTS, type EffectName, LIVE, LIVE_EFFECTS, STILL_EFFECTS } from "./shaders";

const isEffect = (name: string): name is EffectName => (EFFECTS as readonly string[]).includes(name);
const DEFAULT_MS = 400;

/** The screen effects of one stage: how strong each is, and which are drawn at all. */
export class EffectsState {
  readonly amounts: Readonly<Record<EffectName, AnimatedValue>>;
  readonly #targets = signal<Partial<Record<EffectName, number>>>({});
  /** The latest change of each, so that an old one's end does not stop a new one. */
  readonly #turns: Partial<Record<EffectName, number>> = {};

  constructor() {
    this.amounts = Object.fromEntries(EFFECTS.map((name) => [name, createAnimatedValue(0)])) as Record<
      EffectName,
      AnimatedValue
    >;
  }

  /** The strengths of the effects on screen, those going away included. */
  get active(): Partial<Record<EffectName, number>> {
    return this.#targets();
  }

  apply(snapshot: StageSnapshot, cues: readonly StageCue[], instant: boolean): void {
    const wanted = new Map(snapshot.effects.map((effect) => [effect.name, effect.intensity]));
    for (const name of EFFECTS) {
      const to = wanted.get(name) ?? 0;
      const from = untracked(() => this.#targets())[name];
      if (to === (from ?? 0)) continue;
      const cue = cues.find((cue) => cue.cue === "effect" && cue.name === name);
      const duration = instant ? 0 : cue !== undefined && "duration_ms" in cue ? cue.duration_ms : DEFAULT_MS;
      void this.#change(name, to, duration);
    }
    for (const cue of cues) if (cue.cue === "burst" && isEffect(cue.name)) void this.#burst(cue.name, cue.intensity, cue.duration_ms);
  }

  async #change(name: EffectName, to: number, duration: number): Promise<void> {
    const turn = this.#turn(name, to);
    if (duration === 0) this.amounts[name].set(to);
    else await this.amounts[name].timing(to, { duration, easing: "easeInOut" });
    if (to === 0 && turn === this.#turns[name]) this.#remove(name);
  }

  /** In fast, out slowly, and over. */
  async #burst(name: EffectName, intensity: number, duration: number): Promise<void> {
    if (LIVE.has(name) && reduceMotion()) return;
    const peak = name === "flash" && reduceMotion() ? intensity / 3 : intensity;
    const turn = this.#turn(name, peak);
    await this.amounts[name].keyframes(
      [
        { offset: 0, value: 0, easing: "easeOut" },
        { offset: 0.12, value: peak, easing: "easeOut" },
        { offset: 1, value: 0 },
      ],
      { duration },
    );
    if (turn === this.#turns[name]) this.#remove(name);
  }

  #turn(name: EffectName, to: number): number {
    this.#targets.update((all) => ({ ...all, [name]: to }));
    const turn = (this.#turns[name] ?? 0) + 1;
    this.#turns[name] = turn;
    return turn;
  }

  #remove(name: EffectName): void {
    this.#targets.update(({ [name]: _gone, ...rest }) => rest);
  }
}

export interface EffectsProps {
  effects: EffectsState;
  /** The effects that move stand still. */
  paused?: boolean;
  children: JSX.Element;
}

/** Draws the stage through the effects that are on. Without any it is drawn as it is. */
export function Effects(props: EffectsProps) {
  const active = () => props.effects.active;
  const source = () => {
    const names = Object.keys(active()) as EffectName[];
    if (names.length === 0 || !shadersAvailable()) return undefined;
    return names.some((name) => LIVE.has(name)) ? LIVE_EFFECTS : STILL_EFFECTS;
  };
  // Without a GPU: what CSS filters can do.
  const filter = () => {
    const { sepia, blur } = active();
    if (shadersAvailable() || (!sepia && !blur)) return "none";
    return `sepia(${sepia ?? 0}) blur(${(blur ?? 0) * 12}px)`;
  };
  return (
    <View class="absolute inset-0">
      <ShaderEffect
        class="absolute inset-0"
        source={source()}
        uniforms={{ ...props.effects.amounts }}
        paused={(props.paused ?? false) || reduceMotion()}
        style={{ filter: filter() }}
      >
        {props.children}
      </ShaderEffect>
      <If when={!shadersAvailable()}>
        <View class="pointer-events-none absolute inset-0 bg-white" style={{ opacity: props.effects.amounts.flash }} />
        <View
          class="absolute inset-0"
         
          style={{
            opacity: props.effects.amounts.vignette,
            backgroundImage: "radial-gradient(circle at 50% 50%, transparent 45%, rgb(0 0 0 / 0.85) 100%)",
          }}
        />
      </If>
    </View>
  );
}
