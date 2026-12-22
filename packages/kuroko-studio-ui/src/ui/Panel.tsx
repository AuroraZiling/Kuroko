import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { RING } from "./surface";

/** How many of something: `2 scenes`, `1 scene`, `No scenes`. */
export function counted(count: number, one: string, many = `${one}s`): string {
  return count === 1 ? `1 ${one}` : `${count === 0 ? "No" : count} ${many}`;
}

/** What a panel's list holds, with its commands at the end. The panel's tab has its name. */
export function Heading(props: { title: string; children?: JSX.Element }) {
  return (
    <View class="h-9 flex-row items-center gap-1.5 pr-1.5 pl-3.5">
      <Text role="header" class="flex-1 text-xs text-muted-foreground tabular-nums">{props.title}</Text>
      {props.children}
    </View>
  );
}

export interface EmptyProps {
  icon: IconName;
  title: string;
  /** What to do about it. */
  hint: string;
  children?: JSX.Element;
}

/** What a panel says while it has nothing to show. */
export function Empty(props: EmptyProps) {
  return (
    <View class="flex-1 items-center justify-center gap-3 p-6">
      <Icon name={props.icon} size="lg" class="tint-faint" />
      <View class="max-w-72 items-center gap-1">
        <Text class="text-center text-sm font-medium text-foreground">{props.title}</Text>
        <Text class="text-center text-xs leading-4 text-pretty text-muted-foreground">{props.hint}</Text>
      </View>
      {props.children}
    </View>
  );
}

/** A form's sheet: one column that never grows too wide to read. */
export function Sheet(props: { children: JSX.Element }) {
  return (
    <Scroll class="flex-1">
      <View class="w-full max-w-220 gap-8 self-center px-8 py-7">{props.children}</View>
    </Scroll>
  );
}

/** One part of a sheet. */
export function Section(props: { title: string; hint?: string; actions?: JSX.Element; children: JSX.Element }) {
  return (
    <View class="gap-3">
      <View class="flex-row items-end gap-3">
        <View class="flex-1 gap-0.5">
          <Text role="header" class="text-sm font-semibold text-foreground">{props.title}</Text>
          <If when={props.hint}>{(hint) => <Text class="text-xs leading-4 text-muted-foreground">{hint()}</Text>}</If>
        </View>
        {props.actions}
      </View>
      {props.children}
    </View>
  );
}

export interface RowProps {
  title: string;
  /** Said after the title, quieter. */
  detail?: string;
  icon?: IconName;
  /** A color of the game's in place of an icon. */
  swatch?: string;
  selected?: boolean;
  /** How far it is inside others. */
  depth?: number;
  /** Something about it asks for attention. */
  mark?: "error" | "warning" | "unsaved";
  /** What the mark says to who cannot see it. */
  markLabel?: string;
  onPress: () => void;
}

const MARKS = { error: "bg-destructive", warning: "bg-warning", unsaved: "bg-accent" } as const;

/** A line of a list that opens something. */
export function Row(props: RowProps) {
  const label = () => [props.title, props.detail, props.markLabel].filter(Boolean).join(", ");
  return (
    <Base
      accessibilityLabel={label()}
      accessibilityState={{ selected: props.selected ?? false }}
      onPress={props.onPress}
      class={`h-7 flex-row items-center gap-2 rounded-(--radius-control) pr-2 transition-colors duration-120 ${RING} ${props.selected ? "bg-chosen" : "hover:bg-hover active:bg-press"}`}
      style={{ paddingLeft: 8 + (props.depth ?? 0) * 14 }}
    >
      <If when={props.swatch}>
        {(color) => <View class="size-2.5 rounded-full" style={{ backgroundColor: color() }} />}
      </If>
      <If when={props.icon}>
        {(icon) => <Icon name={icon()} size="sm" class={props.selected ? "tint-accent" : "tint-faint"} />}
      </If>
      <Text class={`truncate shrink text-sm text-foreground ${props.selected ? "font-medium" : ""}`}>
        {props.title}
      </Text>
      <View class="min-w-0 flex-1 basis-0">
        <Text class="truncate text-xs text-faint">{props.detail ?? ""}</Text>
      </View>
      <If when={props.mark}>{(mark) => <View class={`size-1.5 rounded-full ${MARKS[mark()]}`} />}</If>
    </Base>
  );
}
