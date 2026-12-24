import { Text, View } from "nsh";
import { Slider as Base } from "nsh/base";

import { useSounds } from "./sounds";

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
  const { moved } = useSounds(() => !props.disabled);
  return (
    <View class="h-11 flex-row items-center gap-4">
      <Text class="w-48 text-base text-foreground">{props.label}</Text>
      <Base
        {...moved}
        accessibilityLabel={props.label}
        value={props.value}
        min={props.min ?? 0}
        max={props.max ?? 100}
        step={props.step ?? 1}
        disabled={props.disabled}
        onChange={({ value }) => typeof value === "number" && props.onChange(value)}
        class="flex-1 disabled:opacity-45"
        trackClass="h-11 justify-center"
        indicatorClass="h-1.5 rounded-full bg-muted"
        rangeClass="rounded-full bg-primary"
        thumbClass="size-5 rounded-full border-2 border-primary bg-card shadow-sm transition-transform duration-120 hover:scale-110 active:scale-120 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      />
      <Text class="w-16 text-right text-sm text-muted-foreground tabular-nums">{props.format(props.value)}</Text>
    </View>
  );
}
