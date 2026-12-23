import type { JSX } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

import { RING } from "./surface";

/** A few things to choose one of by how they look. The arrow keys lead from one to the next. */
export function Choose(props: { label: string; class?: string; children: JSX.Element }) {
  return (
    <RadioGroup accessibilityLabel={props.label} class={props.class}>
      {props.children}
    </RadioGroup>
  );
}

export interface ChoiceProps {
  label: string;
  chosen: boolean;
  class?: string;
  onChoose: () => void;
  children: JSX.Element;
}

/** One of them, as a card. */
export function Choice(props: ChoiceProps) {
  return (
    <Radio
      accessibilityLabel={props.label}
      checked={props.chosen}
      onChange={props.onChoose}
      class={`rounded-(--radius-card) border transition-colors duration-120 ${props.chosen ? "border-accent bg-chosen" : "border-border bg-card hover:bg-muted active:bg-press"} ${RING} ${props.class ?? ""}`}
    >
      {props.children}
    </Radio>
  );
}
