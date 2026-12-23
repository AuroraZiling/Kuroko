import { signal, Text, View } from "nsh";
import { ColorArea, ColorPicker, ColorSlider } from "nsh/base";

import { TextInput } from "./Input";
import { Popover } from "./Popover";
import { FIELD, RING } from "./surface";

export interface ColorInputProps {
  label: string;
  /** `#rrggbb`, or `rgba(…)` where `alpha` is on. */
  value: string;
  alpha?: boolean;
  /** Hears the color move. */
  onInput?: (value: string) => void;
  /** Hears the color once it is chosen. */
  onChange: (value: string) => void;
}

const THUMB = "rounded-full border-2 border-white shadow-md";
const REST_MS = 250;

/** A color with its picker. */
export function ColorInput(props: ColorInputProps) {
  const moving = signal<string | null>(null);
  const value = () => moving() ?? props.value;
  let rest: number | undefined;
  const move = (color: string) => {
    moving.set(color);
    props.onInput?.(color);
    clearTimeout(rest);
    rest = setTimeout(settle, REST_MS);
  };
  const settle = () => {
    clearTimeout(rest);
    const color = moving();
    moving.set(null);
    if (color !== null && color !== props.value) props.onChange(color);
  };
  return (
    <Popover
      label={props.label}
      onOpenChange={(open) => !open && settle()}
      trigger={
        <View
          accessibilityLabel={`${props.label}: ${value()}`}
          class={`h-9 flex-row items-center gap-2 px-2.5 hover:bg-muted ${FIELD} ${RING}`}
        >
          <View class="size-4 rounded-sm border border-input" style={{ backgroundColor: value() }} />
          <Text class="truncate flex-1 font-mono text-note text-foreground">{value()}</Text>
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
          accessibilityLabel="Saturation and brightness"
          class="h-36"
          panelClass="rounded-(--radius-control)"
          thumbClass={`size-4 ${THUMB}`}
          fillThumb
        />
        <ColorSlider
          channel="hue"
          accessibilityLabel="Hue"
          class="h-4 justify-center px-2"
          trackClass="h-2.5 rounded-full"
          thumbClass={`size-4 ${THUMB}`}
          fillThumb
        />
        <If when={props.alpha}>
          <ColorSlider
            channel="alpha"
            accessibilityLabel="Opacity"
            class="h-4 justify-center px-2"
            trackClass="h-2.5 rounded-full"
            thumbClass={`size-4 ${THUMB}`}
            fillThumb
          />
        </If>
        <TextInput label={`${props.label} as text`} mono value={value()} onChange={props.onChange} />
      </ColorPicker>
    </Popover>
  );
}
