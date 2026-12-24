import { Text, View } from "nsh";
import { Switch as Base } from "nsh/base";
import { t } from "nsh/i18n";

import { useControl } from "./control";

export interface SwitchProps {
  label: string;
  /** What it does, under the label. */
  hint?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

/** A labeled switch: the whole row turns it. */
export function Switch(props: SwitchProps) {
  const { moved, press, ring } = useControl(() => props.onChange(!props.checked), {
    label: () => props.label,
    state: () => t(props.checked ? "voicing.checked" : "voicing.unchecked"),
    hint: () => props.hint,
  });
  return (
    <Base
      {...moved}
      accessibilityLabel={props.label}
      accessibilityDescription={props.hint}
      checked={props.checked}
      onChange={press}
      class={`min-h-11 flex-row-reverse items-center justify-between gap-4 rounded-(--radius) focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-ring ${ring()}`}
      trackClass="h-7 w-12 justify-center rounded-full bg-muted px-1 transition-colors duration-200 checked:bg-primary"
      thumbClass="size-5 rounded-full bg-card shadow-sm transition-transform duration-200 ease-out motion-reduce:duration-0 checked:translate-x-5"
    >
      <View class="flex-1 gap-0.5">
        <Text class="text-base text-foreground">{props.label}</Text>
        <If when={props.hint}>{(hint) => <Text class="text-sm text-muted-foreground">{hint()}</Text>}</If>
      </View>
    </Base>
  );
}
