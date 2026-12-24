import { computed, type JSX, platform, reduceMotion, ShaderEffect, shadersAvailable, type Signal, signal, View } from "nsh";

import type { StageCue } from "../runtime/protocol";
import { css, curve, type Rgb, Tween, WHITE } from "./play";
import type { Moment } from "./pulse";
import { EFFECTS, type EffectName, LIVE_EFFECTS, STILL_EFFECTS } from "./shaders";

const isEffect = (name: string): name is EffectName => (EFFECTS as readonly string[]).includes(name);
/** How long an effect takes to come where no cue says so, in seconds. */
const DEFAULT_S = 0.4;
/** How much of a burst's time it takes to come. */
const RISE = 0.12;

/** The programs of the game's own effects, by name. */
export type EffectPrograms = Readonly<Record<string, string>>;

/** How a change is shown. `calm`: the player asked for less motion, so things fade and nothing moves. */
export type How = "moving" | "calm" | "instant";

interface Strength {
  lasting: Tween;
  /** One that comes at once and goes slowly. */
  burst: { start: number; length: number; peak: number } | null;
}

/** How strong the effects on the stage are, or on one that is there, and how they come and go. */
export class Strengths {
  readonly #all = new Map<string, Strength>();
  /** Those that are on now, by name. */
  readonly now: Signal<Readonly<Record<string, number>>> = signal({});

  /** Goes to `wanted` with the cues that are for `on`; `undefined` is the stage. */
  change(
    wanted: readonly { name: string; intensity: number }[],
    cues: readonly StageCue[],
    on: string | undefined,
    { now }: Moment,
    how: How,
  ): void {
    const all = this.#all;
    const get = (name: string) => {
      const known = all.get(name) ?? { lasting: new Tween(0), burst: null };
      all.set(name, known);
      return known;
    };
    if (how === "instant") all.clear();
    for (const { name } of wanted) get(name);
    for (const cue of cues) {
      if (cue.cue !== "burst" || cue.on !== on || how === "instant") continue;
      const share = how === "moving" ? 1 : cue.name === "flash" ? 1 / 3 : 0;
      get(cue.name).burst = { start: now, length: Math.max(1, cue.duration_ms) / 1000, peak: cue.intensity * share };
    }
    for (const [name, { lasting }] of all) {
      const to = wanted.find((effect) => effect.name === name)?.intensity ?? 0;
      if (lasting.to === to) continue;
      const cue = cues.find((cue) => cue.cue === "effect" && cue.on === on && cue.name === name);
      const length = cue?.cue === "effect" ? cue.duration_ms / 1000 : DEFAULT_S;
      lasting.go(to, now, how === "instant" ? 0 : length, curve("ease_in_out"));
    }
  }

  step({ now }: Moment): true | null {
    let moving = false;
    const on: Record<string, number> = {};
    for (const [name, { lasting, burst }] of this.#all) {
      const passed = burst === null ? 1 : (now - burst.start) / burst.length;
      let strength = lasting.at(now);
      if (burst !== null && passed < 1) {
        const share = passed < RISE ? curve("ease_out")(passed / RISE) : 1 - (passed - RISE) / (1 - RISE);
        strength = Math.max(strength, burst.peak * share);
      }
      if (strength > 0) on[name] = strength;
      const moves = passed < 1 || lasting.moving(now);
      if (moves) moving = true;
      else if (lasting.to === 0) this.#all.delete(name);
    }
    const before = this.now();
    const names = Object.keys(on);
    if (names.length !== Object.keys(before).length || names.some((name) => before[name] !== on[name])) this.now.set(on);
    return moving ? true : null;
  }
}

/**
 * Whether the graphics card colors views here. On the web the picture it gets of them has nothing that is turned or
 * blended, so what CSS can do is left to CSS there.
 */
const shades = () => platform.os !== "web" && shadersAvailable();

/** How far the strongest blur reaches, against the stage's height: a Gaussian as wide as the disc of `shaders.ts`. */
const BLUR = 0.0102;

/**
 * What CSS does of the effects that are on, in a stage of this height; `alone` for one character. Where the graphics
 * card colors views it is nothing, but for a `video`, of which that card has no picture.
 */
export function filterOf(now: Readonly<Record<string, number>>, height: number, alone: boolean, video = false): string {
  if (shades() && !video) return "";
  const { sepia = 0, blur = 0, flash = 0 } = now;
  const parts = [];
  if (blur > 0) parts.push(`blur(${(blur * BLUR * height).toFixed(2)}px)`);
  if (sepia > 0) parts.push(`sepia(${sepia.toFixed(3)})`);
  // To white, and only where there is something.
  if (alone && flash > 0) parts.push(`invert(1) brightness(${(1 - flash).toFixed(3)}) invert(1)`);
  return parts.join(" ");
}

export interface EffectsProps {
  effects: Strengths;
  programs?: EffectPrograms;
  /** The effects that move stand still. */
  paused?: boolean;
  /** They are on one character, and not on the stage. */
  alone?: boolean;
  /** What the colors are multiplied by. */
  tint?: Rgb;
  children: JSX.Element;
}

/**
 * Draws something through the effects that are on: Kuroko's in one program, and over them each of the game's own, by
 * name. Without any it is drawn as it is.
 */
export function Effects(props: EffectsProps) {
  const now = props.effects.now;
  const amount = (name: string) => now()[name] ?? 0;
  const still = () => (props.paused ?? false) || reduceMotion();
  const through = (stage: JSX.Element, name: string): JSX.Element => {
    const program = computed(() => (amount(name) > 0 && shadersAvailable() ? props.programs?.[name] : undefined));
    return (
      <ShaderEffect class="absolute inset-0" source={program()} uniforms={{ amount: amount(name) }} paused={still()}>
        {stage}
      </ShaderEffect>
    );
  };
  const own = Object.keys(props.programs ?? {}).filter((name) => !isEffect(name));
  return own.reduce(through, <Built {...props} still={still()} />);
}

/** The effects every game has. */
function Built(props: EffectsProps & { still: boolean }) {
  const now = props.effects.now;
  const amount = (name: EffectName) => (shades() || name === "glitch" ? (now()[name] ?? 0) : 0);
  // Everywhere: of a copy that only has the color, the picture of an effect around it would have the whole box.
  const tint = () => props.tint ?? WHITE;
  const source = computed(() => {
    const colored = tint().some((part) => part < 1);
    if (!shadersAvailable() || (!colored && EFFECTS.every((name) => amount(name) === 0))) return undefined;
    return amount("glitch") > 0 ? LIVE_EFFECTS : STILL_EFFECTS;
  });
  return (
    <View class="absolute inset-0">
      <ShaderEffect
        class="absolute inset-0"
        source={source()}
        uniforms={{
          tint: css(tint()),
          sepia: amount("sepia"),
          blur: amount("blur"),
          vignette: amount("vignette"),
          flash: amount("flash"),
          glitch: amount("glitch"),
          alone: props.alone ? 1 : 0,
        }}
        paused={props.still}
      >
        {props.children}
      </ShaderEffect>
      <If when={!shades() && !props.alone}>
        <View class="pointer-events-none absolute inset-0 overflow-hidden" style={{ opacity: now().vignette ?? 0 }}>
          <View class="absolute" style={VIGNETTE} />
        </View>
        <View class="pointer-events-none absolute inset-0 bg-white" style={{ opacity: now().flash ?? 0 }} />
      </If>
    </View>
  );
}

/** The darkness of `shaders.ts` toward the edges. A gradient here ends at the sides of its view, which is larger. */
const VIGNETTE = (() => {
  const [inner, outer, reach] = [0.42, 1.08, 1.42];
  const stops = [0, 0.2, 0.4, 0.6, 0.8, 1].map((x) => {
    const at = (inner + (outer - inner) * x) / outer;
    return `rgb(0 0 0 / ${(0.92 * x * x * (3 - 2 * x)).toFixed(3)}) ${(at * 100).toFixed(1)}%`;
  });
  const beyond = (scale: number) => `${Number(((0.5 - outer / reach / scale) * 100).toFixed(1))}%` as const;
  const [x, y] = [beyond(1.15), beyond(1)];
  return { left: x, right: x, top: y, bottom: y, backgroundImage: `radial-gradient(closest-side at 50% 50%, ${stops.join(", ")})` };
})();
