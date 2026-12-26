import { Text, View } from "nsh";
import { Switch as Base } from "nsh/base";

import { focusing } from "./focus";
import { RING } from "./surface";

export interface SwitchProps {
  label: string;
  /** What it does, under the label. */
  hint?: string;
  /** In a `Field`, which says the label already. */
  bare?: boolean;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

/** A labeled switch: the whole row turns it. */
export function Switch(props: SwitchProps) {
  return (
    <Base
      ref={focusing()}
      accessibilityLabel={props.label}
      checked={props.checked}
      onChange={({ checked }) => props.onChange(checked)}
      class={`min-h-9 flex-row-reverse items-center justify-between gap-3 rounded-(--radius-control) ${props.bare ? "self-start" : ""} ${RING}`}
      trackClass="h-5 w-9 justify-center rounded-full bg-input px-0.5 transition-colors duration-180 checked:bg-accent"
      thumbClass="size-4 rounded-full bg-thumb shadow-sm transition-transform duration-180 ease-out motion-reduce:duration-0 checked:translate-x-4"
    >
      <If when={!props.bare}>
        <View class="flex-1 gap-0.5">
          <Text class="text-body text-foreground">{props.label}</Text>
          <If when={props.hint}>{(hint) => <Text class="text-note text-faint">{hint()}</Text>}</If>
        </View>
      </If>
    </Base>
  );
}
