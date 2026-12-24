import { type JSX, Text } from "nsh";
import { Button as Base } from "nsh/base";

import { useControl } from "./control";
import { FrameContext } from "./frame";
import { Icon, type IconName } from "./Icon";

export interface ButtonProps {
  /** `primary`: the one main action. `secondary`: beside it. `ghost`: quiet. `danger`: takes something away. `stage`: on a picture. */
  variant?: "primary" | "secondary" | "ghost" | "danger" | "stage";
  size?: "sm" | "md" | "lg";
  /** Where the label stands (default: the middle). */
  align?: "start" | "center";
  icon?: IconName;
  disabled?: boolean;
  /** A controller comes to it first. */
  leads?: boolean;
  /** Where it stands: `"self-start"`, `"flex-1"`. */
  class?: string;
  /** What it is drawn with in the place of a surface, and the room that keeps clear at its sides. */
  picture?: { view: JSX.Element; clear: number } | null;
  onPress: () => void;
  children: JSX.Element;
}

const SURFACES = {
  primary: "bg-primary hover:bg-primary/90",
  secondary: "border border-border bg-card hover:bg-muted",
  ghost: "hover:bg-muted",
  danger: "border border-destructive/40 bg-card hover:bg-destructive/10",
  stage: "hover:bg-stage-foreground/15",
} as const;
const LABELS = {
  primary: "text-primary-foreground",
  secondary: "text-card-foreground",
  ghost: "text-foreground",
  danger: "text-destructive",
  stage: "text-stage-foreground",
} as const;
const TINTS = {
  primary: "tint-primary-foreground",
  secondary: "tint-card-foreground",
  ghost: "tint-foreground",
  danger: "tint-destructive",
  stage: "tint-stage-foreground",
} as const;
const SIZES = { sm: "h-9 gap-2 px-3", md: "h-11 gap-2 px-4", lg: "h-14 gap-3 px-6" } as const;
const TEXTS = { sm: "text-sm", md: "text-base", lg: "text-xl" } as const;

/** What every pressable shares: its press, its hover and the keyboard's ring. */
export const PRESSABLE =
  "transition duration-120 ease-out active:scale-97 motion-reduce:active:scale-100 " +
  "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-45";

/** The words in a button, which has nothing else. */
const wordsOf = (children: JSX.Element): string =>
  Array.isArray(children) ? children.map(wordsOf).join("") : typeof children === "string" || typeof children === "number" ? String(children) : "";

export function Button(props: ButtonProps) {
  const frame = FrameContext();
  const variant = () => props.variant ?? "secondary";
  const size = () => props.size ?? "md";
  const { moved, press, ring } = useControl(() => props.onPress(), { label: () => wordsOf(props.children), enabled: () => !props.disabled, leads: props.leads });
  return (
    <Base
      {...moved}
      focusable={!frame().picture}
      disabled={props.disabled}
      onPress={press}
      hitSlop={size() === "sm" ? 4 : 0}
      class={`flex-row items-center whitespace-nowrap ${props.align === "start" ? "justify-start" : "justify-center"} rounded-(--radius) ${PRESSABLE} ${props.picture ? "hover:brightness-110" : SURFACES[variant()]} ${SIZES[size()]} ${ring()} ${props.class ?? ""}`}
      style={props.picture ? { paddingHorizontal: Math.max(24, props.picture.clear) } : {}}
    >
      <If when={props.picture}>{(picture) => picture().view}</If>
      <If when={props.icon}>{(icon) => <Icon name={icon()} size={size() === "sm" ? "sm" : "md"} class={TINTS[variant()]} />}</If>
      <Text class={`font-medium ${TEXTS[size()]} ${LABELS[variant()]}`}>{props.children}</Text>
    </Base>
  );
}

export interface IconButtonProps {
  icon: IconName;
  label: string;
  /** `plain`: on a menu. `danger`: takes something away. `stage`: on a picture. */
  variant?: "plain" | "danger" | "stage";
  /** It is on, for one that stays so. */
  on?: boolean;
  disabled?: boolean;
  onPress: () => void;
}

const ICON_SURFACES = { plain: "hover:bg-muted", danger: "hover:bg-muted", stage: "bg-scrim hover:bg-stage" } as const;
const ICON_TINTS = { plain: "tint-foreground", danger: "tint-destructive", stage: "tint-stage-foreground" } as const;

/** A button that shows only an icon; `label` is its name. */
export function IconButton(props: IconButtonProps) {
  const variant = () => props.variant ?? "plain";
  const { moved, press, ring } = useControl(() => props.onPress(), { label: () => props.label, enabled: () => !props.disabled });
  return (
    <Base
      {...moved}
      accessibilityLabel={props.label}
      accessibilityState={props.on === undefined ? {} : { pressed: props.on }}
      disabled={props.disabled}
      onPress={press}
      class={`size-11 items-center justify-center rounded-(--radius) active:scale-94 ${ICON_SURFACES[variant()]} ${PRESSABLE} ${ring()}`}
    >
      <Icon name={props.icon} class={props.on ? "tint-primary" : ICON_TINTS[variant()]} />
    </Base>
  );
}
