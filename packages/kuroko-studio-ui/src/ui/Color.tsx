import { cleanup, signal, Text, View } from "nsh";
import { Button as Base, ColorArea, ColorPicker, ColorSlider } from "nsh/base";
import { parseColor } from "kuroko-player-ui";

import { Later } from "../later";
import { t } from "../words";
import { TextInput } from "./Input";
import { Popover } from "./Popover";
import { meanwhile } from "./Number";
import { FIELD, RING } from "./surface";
import { Tooltip } from "./Tooltip";

/** A color that is there to be taken again. */
export interface Swatch {
  name: string;
  color: string;
}

export interface ColorInputProps {
  label: string;
  /** `#rrggbb`, or `rgba(…)` where `alpha` is on. */
  value: string;
  alpha?: boolean;
  /** Those the game has already. */
  swatches?: readonly Swatch[];
  /** Hears the color move. */
  onInput?: (value: string) => void;
  /** Hears the color once it is chosen, and what somebody else made of it meanwhile. */
  onChange: (value: string, theirs?: string) => void;
}

const THUMB = "rounded-full border-2 border-white shadow-md";
const REST_MS = 250;

/** A color with its picker. */
export function ColorInput(props: ColorInputProps) {
  const moving = signal<string | null>(null);
  const value = () => moving() ?? props.value;
  const resting = new Later(REST_MS);
  cleanup(() => resting.now());
  let began = "";
  const move = (color: string) => {
    if (moving() === null) began = props.value;
    moving.set(color);
    props.onInput?.(color);
    resting.put(() => {
      moving.set(null);
      if (color !== props.value) props.onChange(color, meanwhile(began, props.value, color));
    });
  };
  /** Takes a color as it is, but lets through as much as before. */
  const take = (color: string) => {
    const [red, green, blue] = parseColor(color) ?? [0, 0, 0];
    const alpha = parseColor(value())?.[3] ?? 1;
    resting.drop();
    moving.set(null);
    props.onChange(props.alpha ? `rgba(${red}, ${green}, ${blue}, ${alpha})` : color);
  };
  return (
    <Popover
      label={props.label}
      onOpenChange={(open) => !open && resting.now()}
      trigger={
        <View
          accessibilityLabel={`${props.label}: ${value()}`}
          class={`h-9 flex-row items-center gap-2 px-2.5 hover:bg-muted ${FIELD} ${RING}`}
        >
          <View class="h-5 w-8 rounded-sm border border-input" style={{ backgroundColor: value() }} />
          <Text class="truncate flex-1 font-mono text-note text-muted-foreground">{value()}</Text>
        </View>
      }
    >
      <ColorPicker
        value={value()}
        format={props.alpha ? "rgb" : "hex"}
        onChange={({ formatted }) => move(formatted)}
        class="w-56 gap-3"
      >
        <ColorArea
          accessibilityLabel={t("Saturation and brightness")}
          class="h-36"
          panelClass="rounded-(--radius-control)"
          thumbClass={`size-4 ${THUMB}`}
          fillThumb
        />
        <ColorSlider
          channel="hue"
          accessibilityLabel={t("Hue")}
          class="h-4 justify-center px-2"
          trackClass="h-2.5 rounded-full"
          thumbClass={`size-4 ${THUMB}`}
          fillThumb
        />
        <If when={props.alpha}>
          <ColorSlider
            channel="alpha"
            accessibilityLabel={t("Opacity")}
            class="h-4 justify-center px-2"
            trackClass="h-2.5 rounded-full"
            thumbClass={`size-4 ${THUMB}`}
            fillThumb
          />
        </If>
        <TextInput label={t("%{label} as text", { label: props.label })} mono value={value()} onChange={props.onChange} />
        <If when={(props.swatches?.length ?? 0) > 0}>
          <View class="gap-1.5">
            <Text class="text-note text-faint">{t("In this game")}</Text>
            <View class="flex-row flex-wrap gap-1.5">
              <Each of={props.swatches as Swatch[]} key={({ color }) => color}>
                {(swatch) => (
                  <Base
                    accessibilityLabel={`${swatch().name}: ${swatch().color}`}
                    onPress={() => take(swatch().color)}
                    class={`size-6 rounded-full border border-input transition-transform duration-120 active:scale-90 motion-reduce:active:scale-100 ${RING}`}
                    style={{ backgroundColor: swatch().color }}
                  >
                    <Tooltip label={swatch().name} />
                  </Base>
                )}
              </Each>
            </View>
          </View>
        </If>
      </ColorPicker>
    </Popover>
  );
}
