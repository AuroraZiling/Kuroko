import { Text, untracked, View, type ViewRef } from "nsh";
import { Tab, Tabs as Base } from "nsh/base";

import { Icon, type IconName } from "./Icon";

export interface TabItem<T extends string> {
  value: T;
  label: string;
  icon?: IconName;
}

/** The tabs, for who brings the keyboard there. */
export interface TabsRef {
  /** Gives the keyboard to the one that is open. */
  focus: () => void;
}

export interface TabsProps<T extends string> {
  ref?: (tabs: TabsRef) => void;
  label: string;
  items: readonly TabItem<T>[];
  value: T;
  onChange: (value: T) => void;
  /**
   * What they are for. `segment`: one of a few ways or values. `line`: places to go to, with a line under the one that is
   * open. `quiet`: what of a list shows.
   */
  look?: "segment" | "line" | "quiet";
  /** Smaller, for the top of a pane. */
  size?: "sm" | "md";
  /** They take all the width there is, each as much as its words are long. */
  fill?: boolean;
}

const LOOKS = {
  segment: {
    row: "gap-0.5 rounded-(--radius-card) bg-track p-0.5",
    mark: "inset-y-0.5 rounded-(--radius-control) bg-raised shadow-sm",
    tab: "rounded-(--radius-control)",
    sm: "h-6.5 px-2",
    md: "h-7.5 px-3",
  },
  line: {
    row: "gap-0.5 self-stretch",
    mark: "bottom-0 h-0.5 rounded-full bg-accent",
    tab: "h-full rounded-(--radius-control) focus-visible:-outline-offset-2",
    sm: "px-2.5",
    md: "px-3.5",
  },
  quiet: {
    row: "gap-0.5",
    mark: "inset-y-0 rounded-full border border-input bg-card",
    tab: "rounded-full hover:bg-hover",
    sm: "h-6.5 px-2.5",
    md: "h-7.5 px-3",
  },
} as const;
const TEXTS = { sm: "text-note", md: "text-body" } as const;

/** One of a few, with a mark that slides to it. */
export function Tabs<T extends string>(props: TabsProps<T>) {
  const tabs = new Map<T, ViewRef>();
  const look = () => LOOKS[props.look ?? "segment"];
  props.ref?.({ focus: () => tabs.get(props.value)?.focus() });
  return (
    <Base
      accessibilityLabel={props.label}
      class={`flex-row ${look().row} ${props.fill ? "self-stretch" : props.look === "line" ? "" : "self-center"}`}
      indicatorClass={look().mark}
    >
      <Each of={props.items} key={(item) => item.value}>
        {(item) => (
          <Tab
            ref={(tab: ViewRef) => {
              tabs.set(untracked(item).value, tab);
            }}
            selected={props.value === item().value}
            onPress={() => props.onChange(item().value)}
            class={`group flex-row items-center justify-center gap-1.5 focus-visible:outline-2 focus-visible:outline-ring ${look().tab} ${look()[props.size ?? "md"]} ${props.fill ? "min-w-0 flex-auto" : ""}`}
          >
            <If when={props.look === "line" && props.value !== item().value}>
              {/* Where the pointer is, a line as well, but one of no color. */}
              <View class="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 rounded-full bg-input opacity-0 transition-opacity duration-120 group-hover:opacity-100" />
            </If>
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
