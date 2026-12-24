import { type AnimatedValue, createAnimatedValue, Image, reduceMotion, shadersAvailable, type Signal, signal, untracked, View } from "nsh";

import { follow } from "../follow";
import type { CharacterSnapshot, StageCue } from "../runtime/protocol";
import { Dial } from "./Camera";
import { type EffectPrograms, Effects, filterOf, type How, Strengths } from "./Effects";
import { Layers, layered } from "./Layers";
import { FIGURE_ASPECT, lookOf, SpritePlaceholder, THING_ASPECT } from "./Placeholder";
import {
  blinkAt,
  css,
  curve,
  frameAt,
  type Look,
  mouthAt,
  Played,
  type Pose,
  Repeated,
  REST,
  type Rgb,
  rgb,
  seedOf,
  stillFrame,
  talkingAt,
  Tween,
  type Until,
} from "./play";
import type { Moment } from "./pulse";
import { EASINGS, glide } from "./tween";

/** How tall a sprite of scale 1 is, against the stage. */
export const SPRITE_HEIGHT = 0.9;
/** How far a sliding entrance comes from, against the stage's height. */
const SLIDE = 160 / 1080;
/** A step to the side without a cue, and becoming who speaks. */
export const GLIDE_MS = 400;
export const FOCUS_MS = 180;
const FACE_MS = 160;

/** Who speaks, for their mouths. */
export interface Speech {
  /** How loud the voices are that play, from 0 to 1, by the characters' ids. */
  mouths: Readonly<Record<string, number>>;
  /** Whose line is being written without a voice. */
  talking: string | null;
}

export const SILENCE: Speech = { mouths: {}, talking: null };

/** What two states of a character that are drawn from the same pictures have in common. */
const faceKey = (character: CharacterSnapshot): string => {
  const { layers, offsets, frames, mouth, blink } = character;
  return layers.length > 0 ? JSON.stringify([layers, offsets, frames, mouth, blink]) : `:${lookOf(character)}`;
};

/** One character or prop on stage, from its entrance to the end of its exit. */
export class SpriteState {
  readonly id: string;
  readonly character: Signal<CharacterSnapshot>;
  readonly x: AnimatedValue;
  readonly y: AnimatedValue;
  readonly scale: AnimatedValue;
  readonly opacity = createAnimatedValue(1);
  /** The entrance's and exit's own offset, against the stage's height. */
  readonly slideX = createAnimatedValue(0);
  readonly slideY = createAnimatedValue(0);
  readonly pop = createAnimatedValue(1);
  /** What animations add to where they are, and make of their size. */
  readonly pose = { x: new Dial(0), y: new Dial(0), scale: new Dial(1) };
  /** How far they are turned, and how opaque they are while they stand there. */
  readonly turn: Dial;
  readonly clear: Dial;
  /** What their colors are multiplied by. */
  readonly tint: Signal<Rgb>;
  readonly effects = new Strengths();
  /** On the way out: a snapshot no longer has them. */
  leaving = false;
  readonly #rotate: Tween;
  readonly #opacity: Tween;
  readonly #tint: readonly [Tween, Tween, Tween];
  readonly #repeated = new Repeated();
  #played: Played | null = null;
  /** Which of their pictures are to be seen. Each face has a signal of its own, so that one that goes stays as it is. */
  #look = signal<Look>({ frame: 0, mouth: null, blink: null });
  /** Since when they have this face: frames count from there. */
  #since: number;
  readonly #seed: number;

  constructor(
    character: CharacterSnapshot,
    at: Moment,
    private speech: () => Speech,
  ) {
    this.id = character.id;
    this.character = signal(character);
    this.x = createAnimatedValue(character.x);
    this.y = createAnimatedValue(character.y);
    this.scale = createAnimatedValue(character.scale);
    const { rotate = 0, opacity = 1 } = character;
    const [red, green, blue] = rgb(character.tint);
    this.turn = new Dial(rotate);
    this.clear = new Dial(opacity);
    this.tint = signal<Rgb>([red, green, blue]);
    this.#rotate = new Tween(rotate);
    this.#opacity = new Tween(opacity);
    this.#tint = [new Tween(red), new Tween(green), new Tween(blue)];
    this.#repeated.change(character.animation, at.alive, true);
    this.#since = at.alive;
    this.#seed = seedOf(character.id);
  }

  get look(): Signal<Look> {
    return this.#look;
  }

  /** Takes the place the snapshot gives them. */
  place(next: CharacterSnapshot, cues: readonly StageCue[], at: Moment, how: How): void {
    const now = untracked(() => this.character());
    if (faceKey(next) !== faceKey(now)) {
      this.#since = at.alive;
      this.#look = signal<Look>({ frame: 0, mouth: null, blink: null });
    }
    this.character.set(next);
    this.#repeated.change(next.animation, at.alive, how === "instant");
    const animated = this.animate(cues, at, how);
    const walk = cues.find((cue) => cue.cue === "move" && cue.character === next.id);
    const move = walk?.cue === "move" ? walk : undefined;
    const walks = next.x !== now.x || next.y !== now.y;
    const duration = move?.duration_ms ?? (walks ? GLIDE_MS : FOCUS_MS);
    // What is animated is at its end already, and the animation leads there.
    const still = how !== "moving" || animated;
    const values = [[this.x, next.x], [this.y, next.y], [this.scale, next.scale]] as const;
    if (walks || next.scale !== now.scale) {
      for (const [value, to] of values) {
        if (still) value.set(to);
        else if (move?.ease === "spring") void value.spring(to, { stiffness: 180, damping: 18 });
        else void value.timing(to, { duration, easing: EASINGS[move?.ease ?? "ease_in_out"] ?? "easeInOut" });
      }
    }
    const go = (value: Tween, to: number, ms: number) => {
      if (value.to !== to || ms === 0) value.go(to, at.now, ms / 1000, curve(move?.ease ?? "ease_in_out"));
    };
    go(this.#rotate, next.rotate ?? 0, still ? 0 : duration);
    // What does not move may take its time where nothing else does.
    const fade = how === "instant" || animated ? 0 : how === "calm" ? (move?.duration_ms ?? GLIDE_MS) : duration;
    go(this.#opacity, next.opacity ?? 1, fade);
    rgb(next.tint).forEach((part, i) => go(this.#tint[i]!, part, fade));
  }

  /** Plays the animation the cues have for them, if there is one. */
  animate(cues: readonly StageCue[], { now }: Moment, how: How): boolean {
    this.effects.change(untracked(() => this.character()).effects ?? [], cues, this.id, { now, alive: 0 }, how);
    if (how === "instant") this.#played = null;
    const cue = cues.find((cue) => cue.cue === "animate" && cue.on === this.id);
    if (cue?.cue !== "animate") return false;
    if (how === "moving") this.#played = new Played(cue.keyframes, now);
    return true;
  }

  step(at: Moment): true | number | null {
    const lively = !reduceMotion();
    const pose: Pose = lively ? this.#repeated.at(at.alive) : REST;
    if (this.#played?.moving(at.now) === false) this.#played = null;
    const played = this.#played?.at(at.now) ?? REST;
    this.pose.x.set(played.x + pose.x);
    this.pose.y.set(played.y + pose.y);
    this.pose.scale.set(played.scale * pose.scale);
    this.turn.set(this.#rotate.at(at.now) + played.rotate + pose.rotate);
    // One that plays once says how opaque they are and in which color.
    this.clear.set((played.opacity ?? this.#opacity.at(at.now)) * (pose.opacity ?? 1));
    const color = this.#tint.map((part, i) => (played.tint?.[i] ?? part.at(at.now)) * (pose.tint?.[i] ?? 1));
    const known = untracked(() => this.tint());
    if (color.some((part, i) => part !== known[i])) this.tint.set(color as unknown as Rgb);
    const [look, next] = lively ? this.#looks(at.alive) : [{ frame: stillFrame(this.#now()), mouth: null, blink: null }, null];
    const seen = untracked(() => this.#look());
    if (look.frame !== seen.frame || look.mouth !== seen.mouth || look.blink !== seen.blink) this.#look.set(look);
    const fades = this.effects.step(at) !== null;
    if (fades || this.#played !== null || [this.#rotate, this.#opacity, ...this.#tint].some((part) => part.moving(at.now))) return true;
    return lively && this.#repeated.moving(at.alive) ? at.alive : next;
  }

  #now(): CharacterSnapshot {
    return untracked(() => this.character());
  }

  #looks(alive: number): Until<Look> {
    const character = this.#now();
    const { mouths, talking } = untracked(this.speech);
    const steps = character.mouth?.length ?? 0;
    const [frame, first] = frameAt(character, this.#since, alive);
    const [blink, second] = blinkAt(this.#seed, character.blink?.length ?? 0, alive);
    const level = mouths[this.id];
    const [mouth, third]: Until<number | null> =
      level !== undefined ? [mouthAt(steps, level), null] : talking === this.id ? talkingAt(this.#seed, steps, alive) : [null, null];
    const next = Math.min(first ?? Infinity, second ?? Infinity, third ?? Infinity);
    return [{ frame, mouth, blink }, next === Infinity ? null : next];
  }

  enter(animation: string, duration: number): void {
    const [x, y] = offset(animation);
    if (animation === "none") return;
    this.opacity.set(0);
    void this.opacity.timing(1, { duration, easing: "easeOut" });
    if (reduceMotion()) return;
    this.slideX.set(x);
    this.slideY.set(-y);
    void this.slideX.timing(0, { duration, easing: "easeOut" });
    void this.slideY.timing(0, { duration, easing: "easeOut" });
    if (animation === "pop") {
      this.pop.set(0.92);
      void this.pop.spring(1, { stiffness: 320, damping: 18 });
    }
  }

  /** Resolves once they are gone. */
  async exit(animation: string, duration: number): Promise<void> {
    this.leaving = true;
    if (animation === "none") return;
    if (!reduceMotion()) {
      const [x, y] = offset(animation);
      void this.slideX.timing(x, { duration, easing: "easeIn" });
      void this.slideY.timing(y, { duration, easing: "easeIn" });
      if (animation === "pop") void this.pop.timing(0.92, { duration, easing: "easeIn" });
    }
    await this.opacity.timing(0, { duration, easing: "easeIn" });
  }
}

/** Left and right name the side they come from or go to, up and down the way they move. */
function offset(animation: string): [x: number, y: number] {
  switch (animation) {
    case "slide_left":
      return [-SLIDE, 0];
    case "slide_right":
      return [SLIDE, 0];
    case "slide_up":
      return [0, -SLIDE];
    case "slide_down":
      return [0, SLIDE];
    default:
      return [0, 0];
  }
}

export interface SpriteProps {
  sprite: SpriteState;
  url: (path: string) => string;
  /** The stage's size in points. */
  width: number;
  height: number;
  /** The programs of the game's own effects. */
  programs?: EffectPrograms;
  paused?: boolean;
}

interface Face {
  key: string;
  character: CharacterSnapshot;
  look: Signal<Look>;
  opacity: AnimatedValue;
}

/** Without a graphics card for views a color is a second picture over the first. Else that card multiplies (`Effects`). */
const tintsOver = () => !shadersAvailable();

/** How views blend. On systems that cannot, they lie over what is behind them as ever. */
const BLENDS = { add: "plus-lighter", multiply: "multiply", screen: "screen" } as const;

export function Sprite(props: SpriteProps) {
  const { sprite } = props;
  const character = sprite.character;
  const face = (opacity: number): Face => {
    const now = untracked(() => character());
    return { key: faceKey(now), character: now, look: sprite.look, opacity: createAnimatedValue(opacity) };
  };
  const faces = signal<readonly Face[]>([face(1)]);
  const aspect = signal(untracked(() => character().prop) ? THING_ASPECT : FIGURE_ASPECT);
  const light = glide(character().brightness);

  follow(
    () => character().brightness,
    (brightness) => light.to(brightness, FOCUS_MS),
  );
  follow(character, () => {
    const next = face(0);
    if (faces().at(-1)?.key === next.key) return;
    faces.update((all) => [...all, next]);
    void next.opacity.timing(1, { duration: FACE_MS, easing: "easeOut" }).then(() => {
      // The faces under it are covered now.
      faces.update((all) => all.slice(Math.max(0, all.indexOf(next))));
    });
  });

  const boxHeight = () => props.height * SPRITE_HEIGHT;
  const boxWidth = () => boxHeight() * aspect();
  const filter = () => {
    const dim = light.value() < 0.995 ? `brightness(${light.value().toFixed(3)})` : "";
    return [dim, filterOf(sprite.effects.now(), props.height, true)].filter(Boolean).join(" ") || "none";
  };
  const { pose } = sprite;
  return (
    <View
      class="absolute left-0 top-0"
      accessibilityElementsHidden
      style={{
        width: boxWidth(),
        height: boxHeight(),
        zIndex: character().z,
        opacity: sprite.opacity.mul(sprite.clear.value),
        filter: filter(),
        mixBlendMode: BLENDS[character().blend!] ?? "normal",
        transformOrigin: `${character().anchor_x * 100}% ${character().anchor_y * 100}%`,
        transform: [
          { translateX: sprite.x.add(pose.x.value).mul(props.width).add(sprite.slideX.mul(props.height)).sub(character().anchor_x * boxWidth()) },
          { translateY: sprite.y.add(pose.y.value).add(sprite.slideY).mul(props.height).sub(character().anchor_y * boxHeight()) },
          { rotate: sprite.turn.value },
          { scale: sprite.scale.mul(sprite.pop).mul(pose.scale.value) },
        ],
      }}
    >
      <View class="absolute inset-0" style={{ transform: [{ scaleX: character().flip ? -1 : 1 }] }}>
        <Effects effects={sprite.effects} programs={props.programs} paused={props.paused} tint={sprite.tint()} alone>
          <Each of={faces()} key={(item) => item.key}>
            {(item) => (
              <View class="absolute inset-0" style={{ opacity: item().opacity }}>
                <If when={item().character.layers.length > 0} else={<SpritePlaceholder character={character()} height={boxHeight()} />}>
                  <Pictures face={item()} url={props.url} onSize={({ width, height }) => height > 0 && aspect.set(width / height)} />
                  <If when={tintsOver() && sprite.tint().some((part) => part < 1)}>
                    <View class="absolute inset-0" style={{ mixBlendMode: "multiply" }}>
                      <Pictures face={item()} url={props.url} tint={css(sprite.tint())} />
                    </View>
                  </If>
                </If>
              </View>
            )}
          </Each>
        </Effects>
      </View>
    </View>
  );
}

interface PicturesProps {
  face: Face;
  url: (path: string) => string;
  /** Only their shape, in this color. */
  tint?: string;
  onSize?: (size: { width: number; height: number }) => void;
}

/** The pictures of a face from the bottom up: its layers, its eyes and its mouth. */
function Pictures(props: PicturesProps) {
  const { face } = props;
  const { layers, offsets, frames, blink = [], mouth = [] } = face.character;
  const picture = (file: string, shown: () => boolean) => (
    <Image
      src={props.url(file)}
      fadeDuration={0}
      class="absolute inset-0"
      style={{ objectFit: "contain", objectPosition: "bottom", tintColor: props.tint, opacity: shown() ? 1 : 0 }}
      onLoad={({ size }) => props.onSize?.(size)}
    />
  );
  // Every one is there from the start, so that none is waited for when its time comes.
  const one = (files: readonly string[], at: () => number | null) => files.map((file, i) => picture(file, () => at() === i));
  const rest = layers.slice(1).map((file) => picture(file, () => true));
  return (
    <>
      {frames === undefined ? (
        <Layers layers={layered(layers, offsets, props.url)} tint={props.tint} onSize={props.onSize} />
      ) : (
        [...one(frames.files, () => face.look().frame), ...rest]
      )}
      {one(blink, () => face.look().blink)}
      {one(mouth, () => face.look().mouth)}
    </>
  );
}
