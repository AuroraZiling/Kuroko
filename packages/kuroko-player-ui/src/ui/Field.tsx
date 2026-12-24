import { Text, View } from "nsh";
import { Input } from "nsh/base";

import { VoicingContext } from "../voicing/voicing";

export interface FieldProps {
  label: string;
  value: string;
  /** The most characters it takes. */
  most?: number;
  /** It has the keyboard as soon as it is there. */
  autoFocus?: boolean;
  onChange: (value: string) => void;
  /** Enter was pressed in it. */
  onSubmit?: () => void;
}

/** A line to write in, under its label. */
export function Field(props: FieldProps) {
  const voicing = VoicingContext();
  return (
    <View class="gap-1.5">
      <Text class="text-sm text-muted-foreground">{props.label}</Text>
      <Input
        accessibilityLabel={props.label}
        value={props.value}
        maxLength={props.most}
        autoFocus={props.autoFocus}
        submitBehavior="submit"
        returnKeyType="done"
        onChange={({ value }) => props.onChange(value)}
        onSubmit={() => props.onSubmit?.()}
        onFocusIn={() => voicing?.at([props.label, props.value].filter(Boolean).join(". "))}
        class="h-11 rounded-(--radius) border border-border bg-background px-3 text-base text-foreground focus:outline-2 focus:outline-ring"
      />
    </View>
  );
}
