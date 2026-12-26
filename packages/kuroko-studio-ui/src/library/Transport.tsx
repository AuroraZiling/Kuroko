import { type JSX, Text, View } from "nsh";
import { Slider as Base } from "nsh/base";

import { t } from "../words";

/** `1:24`, and `0:04.2` where tenths tell something. */
export function clock(seconds: number, fine = false): string {
  const whole = Math.floor(seconds + 1e-6);
  const time = `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
  return fine ? `${time}.${Math.floor((seconds + 1e-6 - whole) * 10)}` : time;
}

export interface TimeProps {
  /** Where it is and how long it is, in seconds. */
  position: number;
  whole: number;
  /** The part that repeats. */
  loop?: { start: number; end: number | null } | null;
  label?: string;
  disabled?: boolean;
  class?: string;
  onSeek: (position: number) => void;
}

/** Where something that plays is, and the way to anywhere else in it. */
export function Time(props: TimeProps): JSX.Element {
  // What is short is told by its tenths.
  const fine = () => props.whole < 20;
  const known = () => props.whole > 0;
  const mark = (at: number) => `${(Math.min(at, props.whole) / props.whole) * 100}%` as const;
  return (
    <View class={`flex-row items-center gap-2.5 ${props.class ?? ""}`}>
      <Text testID="passed" class={`${fine() ? "w-11" : "w-9"} text-right text-note text-foreground tabular-nums`}>{clock(props.position, fine())}</Text>
      <View class="h-9 min-w-16 flex-1 justify-center">
        <If when={known() && props.loop ? props.loop : null}>
          {(loop) => (
            <View
              testID="loop"
              accessibilityLabel={t("Repeats from %{start} to %{end}", { start: clock(loop().start, true), end: clock(loop().end ?? props.whole, true) })}
              class="absolute h-2.5 rounded-(--radius-control) border-x-2 border-accent bg-chosen"
              style={{ left: mark(loop().start), right: `${100 - (Math.min(loop().end ?? props.whole, props.whole) / props.whole) * 100}%` }}
            />
          )}
        </If>
        <Base
          accessibilityLabel={props.label ?? t("Where it is")}
          value={Math.min(props.position, props.whole || 1)}
          min={0}
          max={props.whole || 1}
          step={fine() ? 0.1 : 1}
          disabled={props.disabled || !known()}
          onChange={({ value }) => typeof value === "number" && props.onSeek(value)}
          class="flex-1"
          trackClass="h-9 justify-center"
          indicatorClass="h-1 rounded-full bg-input"
          rangeClass="rounded-full bg-accent"
          thumbClass="size-3.5 rounded-full border border-input bg-thumb shadow-sm focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
        />
      </View>
      <Text testID="whole" class={`${fine() ? "w-11" : "w-9"} text-note text-faint tabular-nums`}>{known() ? clock(props.whole, fine()) : "–:––"}</Text>
    </View>
  );
}
