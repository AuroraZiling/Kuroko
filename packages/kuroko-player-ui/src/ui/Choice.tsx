import { Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

export interface ChoiceProps {
  label: string;
  options: readonly { value: string; title: string }[];
  value: string;
  onChange: (value: string) => void;
}

/** One of a few, all in sight. */
export function Choice(props: ChoiceProps) {
  return (
    <View class="gap-2 py-2">
      <Text class="text-base text-foreground">{props.label}</Text>
      <RadioGroup accessibilityLabel={props.label} class="flex-row flex-wrap gap-2">
        <Each of={props.options} key={(option) => option.value}>
          {(option) => (
            <Radio
              checked={props.value === option().value}
              accessibilityLabel={`${props.label}: ${option().title}`}
              onChange={() => props.onChange(option().value)}
              hitSlop={{ top: 4, bottom: 4 }}
              class="group h-9 min-w-11 items-center justify-center rounded-(--radius) border border-border px-4 transition-colors duration-200 hover:border-primary active:scale-97 checked:border-primary checked:bg-primary focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring motion-reduce:active:scale-100"
            >
              <Text class="text-base text-foreground transition-colors duration-200 group-checked:font-medium group-checked:text-primary-foreground">
                {option().title}
              </Text>
            </Radio>
          )}
        </Each>
      </RadioGroup>
    </View>
  );
}
