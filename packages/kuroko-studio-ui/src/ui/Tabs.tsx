import { Text } from "nsh";
import { Tab, Tabs as Base } from "nsh/base";

import { Icon, type IconName } from "./Icon";

export interface TabItem<T extends string> {
  value: T;
  label: string;
  icon?: IconName;
}

export interface TabsProps<T extends string> {
  label: string;
  items: readonly TabItem<T>[];
  value: T;
  onChange: (value: T) => void;
}

/** One of a few, with a mark that slides to it. */
export function Tabs<T extends string>(props: TabsProps<T>) {
  return (
    <Base
      accessibilityLabel={props.label}
      class="flex-row gap-0.5 self-center rounded-(--radius-card) bg-track p-0.5"
      indicatorClass="inset-y-0.5 rounded-(--radius-control) bg-raised shadow-sm"
    >
      <Each of={props.items} key={(item) => item.value}>
        {(item) => (
          <Tab
            selected={props.value === item().value}
            onPress={() => props.onChange(item().value)}
            class="group h-7.5 flex-row items-center gap-1.5 rounded-(--radius-control) px-3 focus-visible:outline-2 focus-visible:outline-ring"
          >
            <If when={item().icon}>
              {(icon) => <Icon name={icon()} size="sm" class="tint-faint group-selected:tint-accent" />}
            </If>
            <Text class="text-body font-medium text-muted-foreground transition-colors duration-120 group-hover:text-foreground group-selected:text-foreground">
              {item().label}
            </Text>
          </Tab>
        )}
      </Each>
    </Base>
  );
}
