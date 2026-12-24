import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { PRESSABLE } from "./surface";
import { Tooltip, type TooltipProps } from "./Tooltip";

export interface ButtonProps {
  /** `primary`: the one main action. `secondary`: beside it. `ghost`: quiet. `danger`: takes something away. */
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md" | "lg";
  icon?: IconName;
  disabled?: boolean;
  /** What a tooltip says about it. */
  hint?: string;
  /** Where it stands: `"self-start"`, `"flex-1"`. */
  class?: string;
  onPress: () => void;
  children: JSX.Element;
}

const SURFACES = {
  primary: "bg-accent hover:bg-accent/90 active:bg-accent/80",
  secondary: "border border-input bg-card hover:bg-muted active:bg-press",
  ghost: "hover:bg-hover active:bg-press",
  danger: "border border-destructive/45 bg-card hover:bg-destructive/10 active:bg-destructive/20",
} as const;
const LABELS = {
  primary: "text-accent-foreground",
  secondary: "text-foreground",
  ghost: "text-foreground",
  danger: "text-destructive",
} as const;
const TINTS = {
  primary: "tint-accent-foreground",
  secondary: "tint-muted-foreground",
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
      <Text class={`font-medium ${TEXTS[size()]} ${LABELS[variant()]}`}>{props.children}</Text>
    </>
  );
}

export function Button(props: ButtonProps) {
  return (
    <Base disabled={props.disabled} onPress={props.onPress} class={surface(props)}>
      <Inside {...props} />
      <If when={props.hint}>{(hint) => <Tooltip label={hint()} placement="top" />}</If>
    </Base>
  );
}

/** How a button looks, for what opens a menu or a popover: those press it themselves. */
export function ButtonFace(props: Look) {
  return (
    <View class={surface(props)}>
      <Inside {...props} />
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
      class={`items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${PRESSABLE} ${props.size === "sm" ? "size-7" : "size-8"} ${props.pressed ? "bg-chosen" : ""}`}
    >
      <Icon name={props.icon} size={props.size === "sm" ? "sm" : "md"} class={tint()} />
      <Tooltip label={props.label} keys={props.keys} placement={props.placement} />
    </Base>
  );
}
