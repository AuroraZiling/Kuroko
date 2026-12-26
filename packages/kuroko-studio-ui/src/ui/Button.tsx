import { type JSX, Text, untracked, View, type ViewRef } from "nsh";
import { Button as Base } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { PRESSABLE } from "./surface";
import { Tooltip, type TooltipProps } from "./Tooltip";

export interface ButtonProps {
  /** `primary`: the one main action. `secondary`: beside it. `ghost`: quiet. `danger`: takes something away. */
  /** `over` is a second one over a game that is played, which wears its own theme: it keeps to what no game has. */
  variant?: "primary" | "secondary" | "over" | "ghost" | "danger";
  size?: "sm" | "md" | "lg";
  icon?: IconName;
  disabled?: boolean;
  /** What a tooltip says about it. */
  hint?: string;
  /** Its keys, beside that. */
  keys?: string;
  /** Where it stands: `"self-start"`, `"flex-1"`. */
  class?: string;
  /** The keyboard goes to it as it appears. */
  focused?: boolean;
  /** For who gives it the keyboard later. */
  ref?: (view: ViewRef) => void;
  onPress: () => void;
  children: JSX.Element;
}

const SURFACES = {
  primary: "bg-accent hover:bg-accent/90 active:bg-accent/80",
  secondary: "border border-input bg-card hover:bg-muted active:bg-press",
  over: "border border-faint/45 bg-popover hover:bg-hover active:bg-press",
  ghost: "hover:bg-hover active:bg-press",
  danger: "border border-destructive/45 bg-card hover:bg-destructive/10 active:bg-destructive/20",
} as const;
const LABELS = {
  primary: "text-accent-foreground",
  secondary: "text-foreground",
  over: "text-popover-foreground",
  ghost: "text-foreground",
  danger: "text-destructive",
} as const;
const TINTS = {
  primary: "tint-accent-foreground",
  secondary: "tint-muted-foreground",
  over: "tint-faint",
  ghost: "tint-muted-foreground",
  danger: "tint-destructive",
} as const;
const SIZES = { sm: "h-8 gap-1.5 px-3", md: "h-9 gap-2 px-3.5", lg: "h-11 gap-2.5 px-5" } as const;
const TEXTS = { sm: "text-note", md: "text-body", lg: "text-body" } as const;

type Look = Pick<ButtonProps, "variant" | "size" | "icon" | "class" | "children">;

const surface = (props: Look) =>
  `flex-row items-center justify-center whitespace-nowrap rounded-(--radius-control) ${PRESSABLE} ${SURFACES[props.variant ?? "secondary"]} ${SIZES[props.size ?? "md"]} ${props.class ?? ""}`;

function Inside(props: Look) {
  const variant = () => props.variant ?? "secondary";
  const size = () => props.size ?? "md";
  return (
    <>
      <If when={props.icon}>
        {(icon) => <Icon name={icon()} size={size() === "sm" ? "sm" : "md"} class={TINTS[variant()]} />}
      </If>
      <Text class={`min-w-0 shrink truncate font-medium ${TEXTS[size()]} ${LABELS[variant()]}`}>{props.children}</Text>
    </>
  );
}

export function Button(props: ButtonProps) {
  const { focused, ref } = untracked(() => ({ focused: props.focused, ref: props.ref }));
  return (
    <Base
      ref={(view) => {
        ref?.(view);
        if (focused) queueMicrotask(() => view.focus());
      }}
      disabled={props.disabled} onPress={props.onPress}
      class={surface(props)}
    >
      <Inside {...props} />
      <If when={props.hint}>{(hint) => <Tooltip label={hint()} keys={props.keys} placement="top" />}</If>
    </Base>
  );
}

/** How a button looks, for what opens a menu or a popover: those press it themselves. */
export function ButtonFace(props: Look & {
  /** It says what is chosen, and opens the others: with an arrow, and cut short where there is no room. */
  chooses?: boolean;
}) {
  return (
    <View class={surface(props)}>
      <Inside {...props} />
      <If when={props.chooses}>
        <Icon name="chevronDown" size="sm" class="tint-faint" />
      </If>
    </View>
  );
}

export interface IconButtonProps {
  icon: IconName;
  /** Its name, which its tooltip shows. */
  label: string;
  keys?: string;
  size?: "sm" | "md";
  /** `danger`: takes something away. */
  variant?: "ghost" | "danger";
  /** For one that stays on: whether it is. */
  pressed?: boolean;
  disabled?: boolean;
  placement?: TooltipProps["placement"];
  align?: TooltipProps["align"];
  onPress: () => void;
}

/** A button that shows only an icon. */
export function IconButton(props: IconButtonProps) {
  const tint = () =>
    props.pressed ? "tint-accent" : props.variant === "danger" ? "tint-destructive" : "tint-muted-foreground";
  return (
    <Base
      accessibilityLabel={props.label}
      accessibilityState={props.pressed === undefined ? undefined : { selected: props.pressed }}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${PRESSABLE} ${props.size === "sm" ? "size-7" : "size-8"} ${props.pressed ? "border border-accent/45 bg-chosen" : ""}`}
    >
      <Icon name={props.icon} size={props.size === "sm" ? "sm" : "md"} class={tint()} />
      <Tooltip label={props.label} keys={props.keys} placement={props.placement} align={props.align} />
    </Base>
  );
}
