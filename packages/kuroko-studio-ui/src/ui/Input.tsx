import { cleanup, type InputRef, type JSX, signal, Text, untracked, View } from "nsh";
import { Input as Base } from "nsh/base";

import { follow } from "kuroko-player-ui";

import { typing } from "./draft";
import { focusing } from "./focus";
import { Icon, type IconName } from "./Icon";
import { FIELD } from "./surface";
import { Tooltip } from "./Tooltip";

export interface TextInputProps {
  /** Its name; it shows it only inside a `Field`. */
  label: string;
  value: string;
  placeholder?: string;
  icon?: IconName;
  /** Several lines, this many at least. */
  rows?: number;
  mono?: boolean;
  disabled?: boolean;
  autoFocus?: boolean;
  /** What is wrong with the value. */
  invalid?: boolean;
  class?: string;
  /** Hears every keystroke. */
  onInput?: (value: string) => void;
  /** Hears the value once it is done: Enter, or the focus goes. */
  onChange?: (value: string) => void;
  onCancel?: () => void;
  /** Hears Enter. */
  onEnter?: () => void;
  /** For who brings the keyboard there. */
  ref?: (input: InputRef) => void;
}

/** A text field that keeps its own draft while it is being typed in. */
export function TextInput(props: TextInputProps) {
  const draft = signal(untracked(() => props.value));
  const arrive = focusing();
  let input: InputRef | undefined;
  let editing = false;
  let dropped = false;
  // What changes elsewhere shows, but never over what was typed.
  let known = untracked(() => props.value);
  follow(
    () => props.value,
    (value) => {
      if (!editing || draft() === known) draft.set(value);
      known = value;
    },
  );
  const commit = () => {
    if (!dropped && draft() !== props.value) props.onChange?.(draft());
    dropped = false;
  };
  let left = () => {};
  // A panel that goes away keeps what was typed in it.
  cleanup(() => {
    left();
    if (editing) commit();
  });
  return (
    <View
      class={`flex-row items-center gap-2 px-2.5 focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/25 ${FIELD} ${props.rows ? "py-2" : "h-9"} ${props.invalid ? "border-destructive" : ""} ${props.class ?? ""}`}
    >
      <If when={props.icon}>{(icon) => <Icon name={icon()} size="sm" class="tint-faint" />}</If>
      <Base
        ref={(ref) => {
          input = ref;
          arrive(ref);
          props.ref?.(ref);
        }}
        accessibilityLabel={props.label}
        value={draft()}
        placeholder={props.placeholder}
        // Names, keys and tags: Windows and macOS would put other words in their place.
        autoCorrect={false}
        multiline={props.rows !== undefined}
        disabled={props.disabled}
        autoFocus={props.autoFocus}
        onChange={({ value }) => {
          draft.set(value);
          props.onInput?.(value);
        }}
        onFocus={() => {
          editing = true;
          left = typing(commit);
        }}
        onBlur={() => {
          editing = false;
          left();
          commit();
          draft.set(props.value);
        }}
        onSubmit={() => {
          if (props.rows !== undefined) return;
          commit();
          props.onEnter?.();
        }}
        onKeyPress={({ key }) => {
          if (key !== "Escape") return;
          dropped = true;
          draft.set(props.value);
          props.onCancel?.();
          input?.blur();
        }}
        class={`flex-1 self-stretch bg-transparent text-body text-foreground placeholder:text-faint outline-none ${props.mono ? "font-mono" : ""}`}
        style={props.rows ? { minHeight: props.rows * 21 } : {}}
      />
    </View>
  );
}

export interface FieldProps {
  label: string;
  /** Under the control: what it is for, or what is wrong. */
  hint?: string;
  problem?: string | null;
  /** `row`: the label beside the control. */
  layout?: "column" | "row";
  /** Marks a value that is not the usual one, and says so. */
  own?: string | null;
  children: JSX.Element;
}

/** A control with its name. */
export function Field(props: FieldProps) {
  const row = () => props.layout === "row";
  return (
    <View class={row() ? "flex-row items-start gap-3" : "gap-1.5"}>
      <View class={`flex-row items-start gap-1.5 ${row() ? "w-28 pt-2.5" : ""}`}>
        <Text class={`shrink text-note ${props.own ? "font-semibold text-foreground" : "font-medium text-muted-foreground"}`}>{props.label}</Text>
        <If when={props.own}>
          {(own) => (
            <View role="image" accessibilityLabel={own()} class="h-4.5 shrink-0 justify-center">
              <View class="size-1.5 rounded-full bg-accent" />
              <Tooltip label={own()} />
            </View>
          )}
        </If>
      </View>
      <View class={`gap-1 ${row() ? "flex-1" : ""}`}>
        {props.children}
        <If when={props.problem ?? props.hint}>
          {(hint) => (
            <Text class={`text-note ${props.problem ? "text-destructive" : "text-faint"}`}>{hint()}</Text>
          )}
        </If>
      </View>
    </View>
  );
}
