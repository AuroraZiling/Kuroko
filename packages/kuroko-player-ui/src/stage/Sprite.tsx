import { type AnimatedValue, createAnimatedValue, Image, reduceMotion, type Signal, signal, untracked, View } from "nsh";

import { follow } from "../follow";
import type { CharacterSnapshot, StageCue } from "../runtime/protocol";
import { FIGURE_ASPECT, lookOf, SpritePlaceholder, THING_ASPECT } from "./Placeholder";
import { EASINGS, glide } from "./tween";

/** How tall a sprite of scale 1 is, against the stage. */
export const SPRITE_HEIGHT = 0.9;
/** How far a sliding entrance comes from, against the stage's height. */
const SLIDE = 160 / 1080;
/** A step to the side without a cue, and becoming who speaks. */
export const GLIDE_MS = 400;
export const FOCUS_MS = 180;
const FACE_MS = 160;

export type Move = StageCue & { cue: "move" };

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
  /** On the way out: a snapshot no longer has them. */
  leaving = false;

  constructor(character: CharacterSnapshot) {
    this.id = character.id;
    this.character = signal(character);
    this.x = createAnimatedValue(character.x);
    this.y = createAnimatedValue(character.y);
    this.scale = createAnimatedValue(character.scale);
  }

  /** Takes the place the snapshot gives them. */
  place(next: CharacterSnapshot, move: Move | undefined, instant: boolean): void {
    const now = untracked(() => this.character());
    this.character.set(next);
    const walks = next.x !== now.x || next.y !== now.y;
    if (!walks && next.scale === now.scale) return;
    const values = [[this.x, next.x], [this.y, next.y], [this.scale, next.scale]] as const;
    for (const [value, to] of values) {
      if (instant || reduceMotion()) {
        value.set(to);
      } else if (move?.ease === "spring") {
        void value.spring(to, { stiffness: 180, damping: 18 });
      } else {
        const duration = move?.duration_ms ?? (walks ? GLIDE_MS : FOCUS_MS);
        void value.timing(to, { duration, easing: EASINGS[move?.ease ?? "ease_in_out"] ?? "easeInOut" });
      }
    }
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
}

interface Face {
  key: string;
  layers: readonly string[];
  opacity: AnimatedValue;
}

export function Sprite(props: SpriteProps) {
  const { sprite } = props;
  const character = sprite.character;
  const face = (opacity: number): Face => {
    const now = untracked(() => character());
    const { layers } = now;
    return { key: layers.length > 0 ? layers.join("|") : `:${lookOf(now)}`, layers, opacity: createAnimatedValue(opacity) };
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
  return (
    <View
      class="absolute left-0 top-0"
      accessibilityElementsHidden
      style={{
        width: boxWidth(),
        height: boxHeight(),
        zIndex: character().z,
        opacity: sprite.opacity,
        filter: light.value() < 0.995 ? `brightness(${light.value().toFixed(3)})` : "none",
        transformOrigin: `${character().anchor_x * 100}% ${character().anchor_y * 100}%`,
        transform: [
          { translateX: sprite.x.mul(props.width).add(sprite.slideX.mul(props.height)).sub(character().anchor_x * boxWidth()) },
          { translateY: sprite.y.mul(props.height).add(sprite.slideY.mul(props.height)).sub(character().anchor_y * boxHeight()) },
          { scale: sprite.scale.mul(sprite.pop) },
        ],
      }}
    >
      <Each of={faces()} key={(item) => item.key}>
        {(item) => (
          <View class="absolute inset-0" style={{ opacity: item().opacity, transform: [{ scaleX: character().flip ? -1 : 1 }] }}>
            <If
              when={item().layers.length > 0}
              else={<SpritePlaceholder character={character()} height={boxHeight()} />}
            >
              <Each of={item().layers} key="index">
                {(layer) => (
                  <Image
                    src={props.url(layer())}
                    fadeDuration={0}
                    class="absolute inset-0"
                    style={{ objectFit: "contain", objectPosition: "bottom" }}
                    onLoad={({ size }) => size.height > 0 && aspect.set(size.width / size.height)}
                  />
                )}
              </Each>
            </If>
          </View>
        )}
      </Each>
    </View>
  );
}
