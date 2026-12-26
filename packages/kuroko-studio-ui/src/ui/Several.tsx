import { Text, View } from "nsh";
import { Checkbox } from "nsh/base";

import { Icon } from "./Icon";
import type { Option } from "./Select";
import { FIELD, RING } from "./surface";

export interface SeveralProps {
  label: string;
  options: readonly Option[];
  values: readonly string[];
  /** Hears those that are on, in the order of the options. */
  onChange: (values: string[]) => void;
}

/** Any of a few: each is pressed on and off by itself. */
export function Several(props: SeveralProps) {
  const turn = (value: string, on: boolean) =>
    props.onChange(props.options.map((option) => option.value).filter((other) => (other === value ? on : props.values.includes(other))));
  return (
    <View role="group" accessibilityLabel={props.label} class="flex-1 flex-row flex-wrap gap-1.5 py-0.5">
      <Each of={props.options as Option[]} key={({ value }) => value}>
        {(option) => {
          const on = () => props.values.includes(option().value);
          return (
            <Checkbox
              accessibilityLabel={option().title}
              checked={on()}
              onChange={({ checked }) => turn(option().value, checked)}
              class={`h-8 flex-row items-center gap-1.5 px-2.5 hover:bg-muted active:bg-press ${FIELD} ${on() ? "border-accent" : ""} ${RING}`}
              indicatorClass="size-4 items-center justify-center rounded-sm border border-input checked:border-accent checked:bg-accent"
              indicator={
                <If when={on()}>
                  <Icon name="check" size="xs" class="tint-accent-foreground" />
                </If>
              }
            >
              <Text class="text-body text-foreground">{option().title}</Text>
            </Checkbox>
          );
        }}
      </Each>
    </View>
  );
}
