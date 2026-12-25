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
  /** Smaller, for the top of a pane. */
  size?: "sm" | "md";
  /** They take all the width there is, each as much as its words are long. */
  fill?: boolean;
}

const SIZES = { sm: "h-6.5 px-2", md: "h-7.5 px-3" } as const;
const TEXTS = { sm: "text-note", md: "text-body" } as const;

/** One of a few, with a mark that slides to it. */
export function Tabs<T extends string>(props: TabsProps<T>) {
  return (
    <Base
      accessibilityLabel={props.label}
      class={`flex-row gap-0.5 rounded-(--radius-card) bg-track p-0.5 ${props.fill ? "self-stretch" : "self-center"}`}
      indicatorClass="inset-y-0.5 rounded-(--radius-control) bg-raised shadow-sm"
    >
      <Each of={props.items} key={(item) => item.value}>
        {(item) => (
          <Tab
            selected={props.value === item().value}
            onPress={() => props.onChange(item().value)}
            class={`group flex-row items-center justify-center gap-1.5 rounded-(--radius-control) focus-visible:outline-2 focus-visible:outline-ring ${SIZES[props.size ?? "md"]} ${props.fill ? "min-w-0 flex-auto" : ""}`}
          >
            <If when={item().icon}>
              {(icon) => <Icon name={icon()} size="sm" class="tint-faint group-selected:tint-accent" />}
            </If>
            <Text class={`truncate font-medium text-muted-foreground transition-colors duration-120 group-hover:text-foreground group-selected:text-foreground ${TEXTS[props.size ?? "md"]}`}>
              {item().label}
            </Text>
          </Tab>
        )}
      </Each>
    </Base>
  );
}
