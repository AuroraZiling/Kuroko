import { type JSX, Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

import { Icon } from "./Icon";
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

/** What a card is called, with a mark on the one that is chosen. */
export function ChoiceTitle(props: { chosen: boolean; class?: string; children: string }) {
  return (
    <View class={`flex-row items-center gap-1.5 ${props.class ?? ""}`}>
      <Text class={`min-w-0 flex-1 text-foreground ${props.chosen ? "font-semibold" : "font-medium"}`}>{props.children}</Text>
      <If when={props.chosen}>
        <Icon name="check" size="sm" class="tint-accent" />
      </If>
    </View>
  );
}
