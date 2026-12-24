import { Text, View } from "nsh";
import { Slider as Base, type SliderRef } from "nsh/base";

import { rightToLeft } from "../language";
import { useControl } from "./control";

export interface SliderProps {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step?: number;
  /** The value as text. */
  format: (value: number) => string;
  disabled?: boolean;
  onChange: (value: number) => void;
}

/** A labeled slider with its value. */
export function Slider(props: SliderProps) {
  const [min, max, step] = [props.min ?? 0, props.max ?? 100, props.step ?? 1];
  let thumb: SliderRef | null = null;
  const { moved, ring } = useControl(() => {}, {
    silent: true,
    label: () => props.label,
    state: () => props.format(props.value),
    enabled: () => !props.disabled,
    focus: () => thumb?.focus(),
    slide(by) {
      // A twentieth of the way at a time, in steps of its own.
      const way = Math.max(1, Math.round((max - min) / step / 20)) * step * (rightToLeft() ? -by : by);
      props.onChange(Math.min(max, Math.max(min, props.value + way)));
    },
  });
  return (
    <View {...moved} class="h-11 flex-row items-center gap-4">
      <Text class="w-48 text-base text-foreground">{props.label}</Text>
      <Base
        ref={(ref) => (thumb = ref)}
        accessibilityLabel={props.label}
        value={props.value}
        min={min}
        max={max}
        step={step}
        disabled={props.disabled}
        onChange={({ value }) => typeof value === "number" && props.onChange(value)}
        class="flex-1 disabled:opacity-45"
        trackClass="h-11 justify-center"
        indicatorClass="h-1.5 rounded-full bg-muted"
        rangeClass="rounded-full bg-primary"
        thumbClass={`size-5 rounded-full border-2 border-primary bg-card shadow-sm transition-transform duration-120 hover:scale-110 active:scale-120 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring ${ring()}`}
      />
      <Text class="w-16 text-end text-sm text-muted-foreground tabular-nums">{props.format(props.value)}</Text>
    </View>
  );
}
