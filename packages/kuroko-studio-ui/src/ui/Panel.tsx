import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { t, tn } from "../words";
import { Icon, type IconName } from "./Icon";
import { RING } from "./surface";
import { Tooltip } from "./Tooltip";

/** How many of something: `2 scenes`, `1 scene`, `No scenes`. */
export function counted(count: number, one: string, many = `${one}s`): string {
  return count === 0 ? t(`No ${many}`) : tn(count, `%{count} ${one}`, `%{count} ${many}`);
}

/** The top of a pane: its name, how many it holds, and its commands at the end. */
export function Heading(props: { title: string; count?: number; children?: JSX.Element }) {
  return (
    <View class="h-12 flex-row items-center gap-1 pr-2 pl-4">
      <View class="flex-1 flex-row items-baseline gap-2">
        <Text role="header" class="text-body font-semibold text-foreground">{props.title}</Text>
        <Text class="text-note text-faint tabular-nums">{props.count === undefined ? "" : `${props.count}`}</Text>
      </View>
      {props.children}
    </View>
  );
}

export interface EmptyProps {
  icon: IconName;
  title: string;
  /** What to do about it. */
  hint: string;
  /** The button that does it. */
  children?: JSX.Element;
}

/** What a pane says while it has nothing to show. */
export function Empty(props: EmptyProps) {
  return (
    <View class="flex-1 items-center justify-center gap-4 p-6">
      <Icon name={props.icon} size="lg" class="tint-faint" />
      <View class="max-w-80 items-center gap-1.5">
        <Text class="text-center text-lead font-semibold text-balance text-foreground">{props.title}</Text>
        <Text class="text-center text-body text-pretty text-muted-foreground">{props.hint}</Text>
      </View>
      {props.children}
    </View>
  );
}

/** A form's sheet: one column that never grows too wide to read. */
export function Sheet(props: { children: JSX.Element }) {
  return (
    <Scroll class="flex-1">
      <View class="w-full max-w-220 gap-9 self-center px-7 py-7">{props.children}</View>
    </Scroll>
  );
}

/** One part of a sheet. */
export function Section(props: { title: string; hint?: string; actions?: JSX.Element; children: JSX.Element }) {
  return (
    <View class="gap-3.5">
      <View class="flex-row items-end gap-3">
        <View class="flex-1 gap-0.5">
          <Text role="header" class="text-lead font-semibold text-foreground">{props.title}</Text>
          <If when={props.hint}>{(hint) => <Text class="text-note text-muted-foreground">{hint()}</Text>}</If>
        </View>
        {props.actions}
      </View>
      {props.children}
    </View>
  );
}

export interface RowProps {
  title: string;
  /** At its end, quieter. */
  detail?: string;
  /** What the detail says to who cannot see it, where it is short. */
  detailLabel?: string;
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
  /** What a tooltip says about it. */
  hint?: string;
  onPress: () => void;
}

const MARKS = { error: "bg-destructive", warning: "bg-warning", unsaved: "bg-accent" } as const;

/** A line of a list that opens something. */
export function Row(props: RowProps) {
  const label = () => [props.title, props.detailLabel ?? props.detail, props.markLabel].filter(Boolean).join(", ");
  return (
    <Base
      accessibilityLabel={label()}
      accessibilityState={{ selected: props.selected ?? false }}
      onPress={props.onPress}
      class={`h-9 flex-row items-center gap-2.5 rounded-(--radius-control) pr-2.5 transition-colors duration-120 ${RING} ${props.selected ? "bg-selected" : "hover:bg-hover active:bg-press"}`}
      style={{ paddingLeft: 10 + (props.depth ?? 0) * 18 }}
    >
      <If when={props.swatch}>
        {(color) => <View class="size-3 rounded-full" style={{ backgroundColor: color() }} />}
      </If>
      <If when={props.icon}>
        {(icon) => <Icon name={icon()} size="sm" class={props.selected ? "tint-accent" : "tint-faint"} />}
      </If>
      <Text class={`min-w-0 flex-1 truncate text-body text-foreground ${props.selected ? "font-medium" : ""}`}>
        {props.title}
      </Text>
      <If when={props.detail}>
        {(detail) => <Text class="max-w-1/2 shrink-0 truncate text-note text-faint tabular-nums">{detail()}</Text>}
      </If>
      <If when={props.mark}>{(mark) => <View class={`size-2 rounded-full ${MARKS[mark()]}`} />}</If>
      <If when={props.hint}>{(hint) => <Tooltip label={hint()} placement="right" />}</If>
    </Base>
  );
}
