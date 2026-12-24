import { Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";
import { t } from "nsh/i18n";

import { useControl } from "./control";

export interface ChoiceOption {
  value: string;
  title: string;
  /** The font its title is in, where it stands for one. */
  font?: string;
}

export interface ChoiceProps {
  label: string;
  options: readonly ChoiceOption[];
  value: string;
  onChange: (value: string) => void;
}

/** One of a few, all in sight. */
export function Choice(props: ChoiceProps) {
  const chip = (option: () => ChoiceOption) => {
    const { moved, press, ring } = useControl(() => props.onChange(option().value), {
      label: () => `${props.label}: ${option().title}`,
      state: () => (props.value === option().value ? t("voicing.selected") : ""),
    });
    return (
      <Radio
        {...moved}
        checked={props.value === option().value}
        accessibilityLabel={`${props.label}: ${option().title}`}
        onChange={press}
        hitSlop={{ top: 4, bottom: 4 }}
        class={`group h-9 min-w-11 items-center justify-center whitespace-nowrap rounded-(--radius) border border-border px-4 transition-colors duration-200 hover:border-primary active:scale-97 checked:border-primary checked:bg-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:active:scale-100 ${ring()}`}
      >
        <Text
          class="text-base text-foreground transition-colors duration-200 group-checked:font-medium group-checked:text-primary-foreground"
          style={option().font === undefined ? {} : { fontFamily: option().font }}
        >
          {option().title}
        </Text>
      </Radio>
    );
  };
  return (
    <View class="gap-2 py-2">
      <Text class="text-base text-foreground">{props.label}</Text>
      <RadioGroup accessibilityLabel={props.label} class="flex-row flex-wrap gap-2">
        <Each of={props.options} key={(option) => option.value}>
          {chip}
        </Each>
      </RadioGroup>
    </View>
  );
}
