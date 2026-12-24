import { Text } from "nsh";
import { Tab, Tabs as Base } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { useSounds } from "./sounds";

export interface TabItem<T extends string> {
  value: T;
  label: string;
  icon?: IconName;
}

export interface TabsProps<T extends string> {
  label: string;
  items: readonly TabItem<T>[];
  value: T;
  /** `rail`: a column beside the content. `row`: over it. */
  variant?: "rail" | "row";
  onChange: (value: T) => void;
}

/** One choice of a few, with a mark that slides to it. */
export function Tabs<T extends string>(props: TabsProps<T>) {
  const rail = props.variant === "rail";
  const tab = (item: () => TabItem<T>) => {
    const { moved, pressed } = useSounds();
    return (
      <Tab
        {...moved}
        selected={props.value === item().value}
        onPress={() => {
          if (props.value !== item().value) pressed();
          props.onChange(item().value);
        }}
        class={`group flex-row items-center gap-3 rounded-(--radius) focus-visible:outline-2 focus-visible:outline-ring ${rail ? "h-11 px-4" : "h-9 min-w-9 justify-center px-3"}`}
      >
        <If when={item().icon}>
          {(icon) => <Icon name={icon()} class="tint-muted-foreground group-selected:tint-primary" />}
        </If>
        <Text class="text-base text-muted-foreground transition-colors duration-120 group-hover:text-foreground group-selected:font-medium group-selected:text-foreground">
          {item().label}
        </Text>
      </Tab>
    );
  };
  return (
    <Base
      accessibilityLabel={props.label}
      orientation={rail ? "vertical" : "horizontal"}
      class={rail ? "gap-1" : "flex-row gap-1 self-start rounded-(--radius) bg-muted p-1"}
      indicatorClass={rail ? "inset-x-0 rounded-(--radius) bg-muted" : "inset-y-1 rounded-(--radius) bg-card shadow-sm"}
    >
      <Each of={props.items} key={(item) => item.value}>
        {tab}
      </Each>
    </Base>
  );
}
