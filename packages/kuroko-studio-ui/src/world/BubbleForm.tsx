import { type Accessor, type JSX, View } from "nsh";

import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { Field, Slider, Switch } from "../ui";
import { t, w } from "../words";
import { FacePreview } from "./FaceForm";

/** How much of the picture stands around the point: of its height. */
const AROUND = 0.3;
const percent = (value: number) => `${Math.round(value * 100)}%`;
const SLIDERS = [w("Across"), w("Down")] as const;

/** Where a bubble points without a word about it: as the engine has it, `Character::bubble_point`. */
function usual({ face }: CharacterCard): [number, number] {
  return typeof face === "object" ? [face.x, Math.min(face.y + face.size * 0.2, 1)] : [0.5, 0.16];
}

/** Where on somebody a speech bubble points. */
export function BubbleForm(props: { studio: Studio; character: Accessor<CharacterCard> }): JSX.Element {
  const { studio, character } = props;
  const set = (point: readonly [number, number] | null) =>
    studio.setCharacter(character().id, ["bubble_anchor"], point && point.map((part) => Math.round(part * 100) / 100));
  return (
    <View class="gap-3">
      <Switch
        label={t("Speech bubbles point at a place of its own")}
        hint={t("Else at the mouth of somebody who stands, or of the face that is cut out.")}
        checked={character().bubble_anchor !== undefined}
        onChange={(own) => set(own ? usual(character()) : null)}
      />
      <If when={character().bubble_anchor}>
        {(point) => (
          <View class="flex-row items-center gap-6">
            <FacePreview studio={studio} character={character()} cut={{ x: point()[0], y: point()[1], size: AROUND }} label={t("What a bubble points at")}>
              <View class="absolute inset-0 items-center justify-center">
                <View class="size-3 rounded-full border-2 border-stage-foreground bg-accent shadow-sm" />
              </View>
            </FacePreview>
            <View class="min-w-0 flex-1">
              <Each of={SLIDERS} key={(label) => label}>
                {(label, at) => (
                  <Field layout="row" label={t(label())}>
                    <Slider
                      label={t("%{label}, of the bubble's point", { label: t(label()) })}
                      min={0}
                      max={1}
                      step={0.01}
                      format={percent}
                      value={point()[at()]!}
                      onChange={(value) => set(at() === 0 ? [value, point()[1]] : [point()[0], value])}
                    />
                  </Field>
                )}
              </Each>
            </View>
          </View>
        )}
      </If>
    </View>
  );
}
