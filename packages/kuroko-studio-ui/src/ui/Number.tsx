import { cleanup, signal, Text, untracked, View } from "nsh";
import { NumberInput as Base, Slider as BaseSlider } from "nsh/base";

import { follow } from "kuroko-player-ui";

import { typing } from "./draft";
import { focusing } from "./focus";
import { Icon } from "./Icon";
import { FIELD } from "./surface";

export interface NumberInputProps {
  label: string;
  value: number | null;
  min?: number;
  max?: number;
  step?: number;
  placeholder?: string;
  class?: string;
  /** Hears the value once it is done, and what somebody else made of it while it was typed. */
  onChange: (value: number | null, theirs?: number | null) => void;
}

/** What a value became while somebody was at it, unless it is what they had before them, or what they want. */
export const meanwhile = <T,>(began: T, now: T, mine: T): T | undefined => (now === began || now === mine ? undefined : now);

/** A number with steppers. */
export function NumberInput(props: NumberInputProps) {
  const draft = signal(untracked(() => props.value));
  let editing = false;
  // What changes elsewhere shows, but never over what was typed.
  let known = untracked(() => props.value);
  follow(
    () => props.value,
    (value) => {
      if (!editing || draft() === known) draft.set(value);
      known = value;
    },
  );
  /** What it was when it was gone into. */
  let began = known;
  const commit = () => {
    if (draft() !== props.value) props.onChange(draft(), editing ? meanwhile(began, props.value, draft()) : undefined);
    began = props.value;
  };
  let left = () => {};
  cleanup(() => left());
  const step = "h-4.25 w-7 items-center justify-center hover:bg-hover active:bg-press";
  return (
    <Base
      ref={focusing()}
      accessibilityLabel={props.label}
      value={draft()}
      min={props.min}
      max={props.max}
      step={props.step ?? 1}
      placeholder={props.placeholder}
      controlsRight
      onChange={({ value }) => {
        draft.set(value);
        if (!editing) commit();
      }}
      onFocus={() => {
        editing = true;
        began = props.value;
        left = typing(commit);
      }}
      onBlur={() => {
        left();
        commit();
        editing = false;
        draft.set(props.value);
      }}
      onSubmit={commit}
      class={`h-9 flex-row items-center overflow-hidden focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/25 ${FIELD} ${props.class ?? ""}`}
      inputClass="flex-1 self-stretch bg-transparent px-2 text-body text-foreground tabular-nums placeholder:text-faint outline-none"
      controlsClass="border-l border-border"
      incrementButtonClass={step}
      decrementButtonClass={step}
      incrementButton={<Icon name="chevronDown" size="sm" class="rotate-180 tint-muted-foreground" />}
      decrementButton={<Icon name="chevronDown" size="sm" class="tint-muted-foreground" />}
    />
  );
}

export interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  /** The value as text. */
  format: (value: number) => string;
  /** Hears it move. */
  onInput?: (value: number) => void;
  /** Hears where it was let go, and what somebody else made of it while it was held. */
  onChange: (value: number, theirs?: number) => void;
}

/** A slider with its value beside it. */
export function Slider(props: SliderProps) {
  const moving = signal<number | null>(null);
  const value = () => moving() ?? props.value;
  let began = 0;
  return (
    <View class="h-9 flex-row items-center gap-3">
      <BaseSlider
        accessibilityLabel={props.label}
        value={value()}
        min={props.min}
        max={props.max}
        step={props.step ?? 1}
        onChange={({ value }) => {
          if (typeof value !== "number") return;
          if (moving() === null) began = props.value;
          moving.set(value);
          props.onInput?.(value);
        }}
        onChangeEnd={({ value }) => {
          if (typeof value === "number") props.onChange(value, moving() === null ? undefined : meanwhile(began, props.value, value));
          moving.set(null);
        }}
        class="flex-1"
        trackClass="h-9 justify-center"
        indicatorClass="h-1 rounded-full bg-input"
        rangeClass="rounded-full bg-accent"
        thumbClass="size-4 rounded-full border border-input bg-thumb shadow-sm transition-transform duration-120 hover:scale-110 active:scale-110 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
      />
      <Text class="w-12 text-right text-note text-muted-foreground tabular-nums">{props.format(value())}</Text>
    </View>
  );
}
