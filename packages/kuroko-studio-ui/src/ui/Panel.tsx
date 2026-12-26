import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { phrases } from "../wording";
import { t, tn } from "../words";
import { Button } from "./Button";
import { Icon, type IconName } from "./Icon";
import { shortened } from "./short";
import { OPEN, RING, SHUT } from "./surface";
import { Tooltip } from "./Tooltip";

/** How many of something: `2 scenes`, `1 scene`, `No scenes`. */
export function counted(count: number, one: string, many = `${one}s`): string {
  return count === 0 ? t(`No ${many}`) : tn(count, `%{count} ${one}`, `%{count} ${many}`);
}

/** The top of a pane: its name, and its commands at the end. */
export function Heading(props: { title: string; children?: JSX.Element }) {
  return (
    <View class="h-12 flex-row items-center gap-1 pr-2 pl-4">
      <Text role="header" class="flex-1 truncate text-body font-semibold text-foreground">{props.title}</Text>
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

/** A search that finds nothing. The list itself has something in it: the way back there is right here. */
export function Unfound(props: { title: string; action?: string; onClear: () => void; class?: string }) {
  return (
    <View class={`items-start gap-2 ${props.class ?? ""}`}>
      <Text class="text-note text-faint">{props.title}</Text>
      <Button size="sm" onPress={props.onClear}>{props.action ?? t("Clear the search")}</Button>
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

/** Something to know about a row, before its detail. */
export interface RowSign {
  /** Without one it is a dot. */
  icon?: IconName;
  /** Its color, as a `tint-*` class. */
  tint?: string;
  /** What it says, also to who cannot see it. */
  label: string;
}

export interface RowProps {
  title: string;
  /** At its end, quieter: a count, which stands under those of the other rows. */
  detail?: string;
  /** What the detail says to who cannot see it, where it is short. */
  detailLabel?: string;
  icon?: IconName;
  selected?: boolean;
  /** `title`: it names what follows. `part`: one of its parts, further in and lower. */
  rank?: "title" | "part";
  /** Its parts are there. */
  open?: boolean;
  /** The caret is in it. */
  cue?: boolean;
  signs?: readonly RowSign[];
  onPress: () => void;
}

/** A line of a list that opens something. */
export function Row(props: RowProps) {
  const signs = () => props.signs ?? [];
  const label = () => phrases([props.title, props.detailLabel ?? props.detail, ...signs().map(({ label }) => label)]);
  const part = () => props.rank === "part";
  const words = () =>
    props.selected || props.open ? "font-semibold text-foreground" : part() ? "text-muted-foreground" : `text-foreground ${props.rank === "title" ? "font-medium" : ""}`;
  const { short, onLayout, onTextLayout } = shortened();
  /** What cannot be read in the row itself. */
  const hint = () => [short() && props.title, ...signs().map(({ label }) => label)].filter(Boolean).join("  ·  ");
  return (
    <Base
      accessibilityLabel={label()}
      accessibilityState={{ selected: props.selected ?? false }}
      onPress={props.onPress}
      class={`${part() ? "h-8" : "h-9"} flex-row items-center gap-2 rounded-(--radius-control) px-2.25 transition-colors duration-120 ${RING} ${props.selected ? OPEN : SHUT}`}
    >
      <If when={props.icon !== undefined || part()}>
        <View class="w-4 items-center">
          <If when={props.cue} else={<If when={props.icon}>{(icon) => <Icon name={icon()} size="sm" class={props.selected || props.open ? "tint-accent" : "tint-faint"} />}</If>}>
            <Icon name="playhead" size="xs" class="tint-accent" />
          </If>
        </View>
      </If>
      <Text class={`min-w-0 flex-1 truncate text-body ${part() ? "ml-2" : ""} ${words()}`} onLayout={onLayout} onTextLayout={onTextLayout}>
        {props.title}
      </Text>
      <Each of={signs()} key={(_, index) => index}>
        {(sign) => (
          <If when={sign().icon} else={<View class="size-2 shrink-0 rounded-full bg-accent" />}>
            {(icon) => <Icon name={icon()} size="xs" class={sign().tint ?? "tint-faint"} />}
          </If>
        )}
      </Each>
      <If when={props.detail}>
        {(detail) => <Text class="min-w-5.5 shrink-0 text-right text-note text-faint tabular-nums">{detail()}</Text>}
      </If>
      <If when={hint() || undefined}>{(hint) => <Tooltip label={hint()} placement="right" />}</If>
    </Base>
  );
}
