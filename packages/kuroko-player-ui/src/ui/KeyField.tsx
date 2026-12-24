import { Text, View } from "nsh";
import { ShortcutInput } from "nsh/base";

import { keyName } from "../keys";
import { useControl } from "./control";

export interface KeyFieldProps {
  /** What the key does. */
  label: string;
  /** The key, as `nsh/keymap` writes it; empty for none. */
  value: string;
  /** What it says without a key. */
  placeholder: string;
  /** What is wrong with the key. */
  warning?: string;
  onChange: (value: string) => void;
}

/** A labeled key: with the keyboard's focus it takes the next one that is pressed. */
export function KeyField(props: KeyFieldProps) {
  const { moved, ring } = useControl(() => {}, {
    silent: true,
    label: () => props.label,
    state: () => (props.value === "" ? props.placeholder : keyName(props.value)),
  });
  return (
    <View class="min-h-11 flex-row items-center justify-between gap-4 py-1">
      <View class="flex-1">
        <Text class="text-base text-foreground">{props.label}</Text>
        <If when={props.warning}>
          {(warning) => (
            <Text accessibilityLiveRegion="polite" class="text-sm text-destructive">
              {warning()}
            </Text>
          )}
        </If>
      </View>
      <ShortcutInput
        {...moved}
        value={props.value}
        placeholder={props.placeholder}
        accessibilityLabel={props.label}
        accessibilityDescription={props.warning}
        onChange={({ value }) => props.onChange(value)}
        class={`h-9 min-w-36 items-center justify-center whitespace-nowrap rounded-(--radius) border border-border bg-background px-3 text-sm text-foreground transition-colors duration-120 hover:border-primary focus:border-primary focus:outline-2 focus:outline-ring data-empty:text-muted-foreground ${ring()}`}
      />
    </View>
  );
}
