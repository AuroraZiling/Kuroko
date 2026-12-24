// What stands in for art that does not exist yet: a storyboard, readable at a
// glance and meant to be looked at. Sizes follow the stage, not the window.
//
// Every gradient has a solid color under it: while a screen effect is on, the
// web draws the stage without gradients.

import { Text, View } from "nsh";
import { t } from "nsh/i18n";

import { Icon } from "../ui/Icon";
import { darken, fade } from "../theme";
import type { Backdrop, CharacterSnapshot } from "../runtime/protocol";

/** What a placeholder calls the picture that is missing: the expression, the outfit and the pose. */
export const lookOf = ({ expression, outfit, pose }: CharacterSnapshot): string =>
  [expression, outfit, pose].filter((part) => part !== undefined).join(" · ");

/** Colors of its own for each key, so that places tell apart. */
function shades(key: string): { top: string; middle: string; bottom: string } {
  let hash = 0;
  for (const letter of key) hash = (hash * 31 + letter.codePointAt(0)!) % 3600;
  const hue = (hash * 137.5) % 360;
  const shade = (turn: number, saturation: number, lightness: number) =>
    `hsl(${((hue + turn) % 360).toFixed(0)} ${saturation}% ${lightness}%)`;
  return { top: shade(0, 24, 34), middle: shade(14, 27, 24), bottom: shade(28, 30, 15) };
}

export interface BackdropPlaceholderProps {
  backdrop: Pick<Backdrop, "kind" | "key" | "description">;
  /** The stage's height in points. */
  height: number;
}

export function BackdropPlaceholder(props: BackdropPlaceholderProps) {
  const unit = () => props.height / 100;
  const { top, middle, bottom } = shades(props.backdrop.key);
  return (
    <View
      class="flex-1"
      style={{ backgroundColor: middle, backgroundImage: `linear-gradient(170deg, ${top}, ${bottom})` }}
    >
      <View
        class="absolute border-stage-foreground/25"
        style={{ top: unit() * 4, bottom: unit() * 4, left: unit() * 5, right: unit() * 5, borderWidth: Math.max(1, unit() * 0.15) }}
      />
      {/* In the corner, as on a storyboard: characters stand in the middle. */}
      <View style={{ gap: unit() * 0.8, marginTop: unit() * 7.5, marginLeft: unit() * 9, maxWidth: "30%" }}>
        <View class="flex-row items-center" style={{ gap: unit() }}>
          <Icon name="gallery" size={unit() * 2.6} class="tint-stage-foreground opacity-60" />
          <Text class="text-stage-foreground/70" style={{ fontSize: unit() * 2.2 }}>
            {props.backdrop.kind === "cg" ? "CG" : t("stage.background")} · {props.backdrop.key}
          </Text>
        </View>
        <Text class="font-semibold text-pretty text-stage-foreground" style={{ fontSize: unit() * 3.4 }}>
          {props.backdrop.description ?? props.backdrop.key}
        </Text>
      </View>
    </View>
  );
}

export interface SpritePlaceholderProps {
  character: CharacterSnapshot;
  /** The box's height in points. */
  height: number;
}

/** Width over height of a character without a picture. */
export const FIGURE_ASPECT = 0.52;

/** Width over height of a prop without a picture. */
export const THING_ASPECT = 1;

function ThingPlaceholder(props: SpritePlaceholderProps) {
  const unit = () => props.height / 100;
  const { top, middle, bottom } = shades(props.character.name);
  return (
    <View
      class="flex-1 items-center justify-center border-stage-foreground/35"
      style={{
        gap: unit() * 3,
        paddingHorizontal: unit() * 8,
        borderRadius: unit() * 8,
        borderWidth: Math.max(1, unit() * 0.8),
        backgroundColor: middle,
        backgroundImage: `linear-gradient(180deg, ${top}, ${bottom})`,
      }}
    >
      <Icon name="gallery" size={unit() * 16} class="tint-stage-foreground opacity-60" />
      <Text class="text-center font-semibold text-stage-foreground" style={{ fontSize: unit() * 9, numberOfLines: 2 }}>
        {props.character.name}
      </Text>
      <If when={props.character.placeholder}>
        {(note) => (
          <Text class="text-center text-stage-foreground/75" style={{ fontSize: unit() * 6.5, numberOfLines: 3 }}>
            {note()}
          </Text>
        )}
      </If>
    </View>
  );
}

export function SpritePlaceholder(props: SpritePlaceholderProps) {
  return (
    <If when={props.character.prop ?? false} else={<FigurePlaceholder {...props} />}>
      <ThingPlaceholder {...props} />
    </If>
  );
}

export interface FacePlaceholderProps {
  name: string;
  color: string;
  expression: string;
  /** How wide and high it is, in points. */
  size: number;
}

/** A face that has no picture yet, beside what they say. */
export function FacePlaceholder(props: FacePlaceholderProps) {
  const unit = () => props.size / 100;
  const color = () => props.color;
  const line = () => Math.max(1, unit() * 1.2);
  return (
    <View
      class="flex-1 items-center overflow-hidden rounded-(--radius)"
      style={{ borderWidth: line(), borderColor: color(), backgroundColor: darken(color(), 0.2) }}
    >
      <View
        style={{
          width: unit() * 42,
          height: unit() * 42,
          marginTop: unit() * 12,
          borderRadius: unit() * 21,
          backgroundColor: darken(color(), 0.52),
        }}
      />
      <View
        class="flex-1 items-center justify-end"
        style={{
          width: unit() * 84,
          marginTop: unit() * 4,
          paddingBottom: unit() * 8,
          borderTopLeftRadius: unit() * 40,
          borderTopRightRadius: unit() * 40,
          backgroundColor: darken(color(), 0.38),
        }}
      >
        <Text class="font-semibold text-stage-foreground" style={{ fontSize: Math.max(10, unit() * 11), numberOfLines: 1 }}>
          {props.expression}
        </Text>
      </View>
    </View>
  );
}

function FigurePlaceholder(props: SpritePlaceholderProps) {
  const unit = () => props.height / 100;
  const color = () => props.character.color;
  const line = () => Math.max(1, unit() * 0.3);
  return (
    <View class="flex-1 items-center">
      <View
        style={{
          width: unit() * 21,
          height: unit() * 21,
          marginTop: unit() * 2,
          borderRadius: unit() * 10.5,
          borderWidth: line(),
          borderColor: color(),
          backgroundColor: darken(color(), 0.45),
          backgroundImage: `linear-gradient(180deg, ${darken(color(), 0.52)}, ${darken(color(), 0.38)})`,
        }}
      />
      <View
        class="w-full flex-1 items-center"
        style={{
          marginTop: unit() * 1.6,
          borderTopLeftRadius: unit() * 20,
          borderTopRightRadius: unit() * 20,
          borderWidth: line(),
          borderBottomWidth: 0,
          borderColor: color(),
          backgroundColor: darken(color(), 0.2),
          backgroundImage: `linear-gradient(180deg, ${darken(color(), 0.27)}, ${darken(color(), 0.1)})`,
          paddingTop: unit() * 9,
          paddingHorizontal: unit() * 4,
          gap: unit() * 1.4,
        }}
      >
        <Text class="text-center font-bold text-stage-foreground" style={{ fontSize: unit() * 4 }}>
          {props.character.name}
        </Text>
        <View style={{ borderRadius: unit() * 2, backgroundColor: fade(color(), 0.35), paddingHorizontal: unit() * 2, paddingVertical: unit() * 0.6 }}>
          <Text class="text-stage-foreground" style={{ fontSize: unit() * 2.4 }}>
            {lookOf(props.character)}
          </Text>
        </View>
        <If when={props.character.placeholder}>
          {(note) => (
            <Text class="text-center text-stage-foreground/75" style={{ fontSize: unit() * 2.2, numberOfLines: 4 }}>
              {note()}
            </Text>
          )}
        </If>
      </View>
    </View>
  );
}
