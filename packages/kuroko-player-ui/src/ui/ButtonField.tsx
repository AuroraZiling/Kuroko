import { cleanup, signal, Text, View } from "nsh";
import { Button } from "nsh/base";

import { type PadButton, signOf } from "../pad/buttons";
import { PadContext } from "../pad/pad";
import { PRESSABLE } from "./Button";
import { useControl } from "./control";
import { Glyph } from "./Glyph";

export interface ButtonFieldProps {
  /** What the button does. */
  label: string;
  /** The button; empty for none. */
  value: string;
  /** What it says without one, and while it waits for one. */
  placeholder: string;
  /** What is wrong with the one that was pressed. */
  warning?: string;
  onChange: (button: PadButton) => void;
}

/** A labeled button of the controller: once it is pressed it takes the next one. */
export function ButtonField(props: ButtonFieldProps) {
  const pad = PadContext();
  const waits = signal(false);
  const wait = (on: boolean) => {
    waits.set(on);
    pad?.take(on ? taken : null);
  };
  const taken = (button: PadButton) => {
    wait(false);
    props.onChange(button);
  };
  cleanup(() => waits() && pad?.take(null));
  const { moved, press, ring } = useControl(() => wait(!waits()), {
    label: () => props.label,
    state: () => signOf(pad?.family() ?? "xbox", props.value)?.words ?? props.placeholder,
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
      <Button
        {...moved}
        accessibilityLabel={props.label}
        accessibilityState={{ pressed: waits() }}
        onPress={press}
        class={`h-9 min-w-36 flex-row items-center justify-center whitespace-nowrap rounded-(--radius) border px-3 ${waits() ? "border-primary" : "border-border bg-background hover:border-primary"} ${PRESSABLE} ${ring()}`}
      >
        <If when={!waits() && props.value} else={<Text class="text-sm text-muted-foreground">{waits() ? "…" : props.placeholder}</Text>}>
          <Glyph button={props.value} />
        </If>
      </Button>
    </View>
  );
}
