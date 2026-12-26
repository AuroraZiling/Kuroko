// Directives as chips: what is seen and heard, and what is noted down, side by side.

import { cleanup, computed, type JSX, signal, Text, View } from "nsh";
import { Button as Base, type RichNodeViewProps } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { fileOf, HEARD } from "../library/hearing";
import { lookOf } from "../library/items";
import { Listen } from "../library/Listen";
import { Stack } from "../library/Stack";
import { itemIn } from "../library/trying";
import type { Studio } from "../studio";
import { ContextMenu, Icon, RING, Tooltip } from "../ui";
import { pair, phrases } from "../wording";
import { t } from "../words";
import { commandsOf } from "./commands";
import { directiveName, directiveTitle, wordsOf } from "./directives";
import { glance } from "./glance";
import { FormBeside } from "./FormBeside";
import type { Rect, Visual } from "./visual";

/** What a directive is about, before its words: a picture of it, a color, or its sign. */
function Mark(props: { studio: Studio; source: string; selected?: boolean }): JSX.Element {
  const look = computed(() => glance(props.studio, props.source));
  const kind = () => look().picture?.kind;
  const shown = { face: "absolute -top-0.5 -left-2.5 h-15 w-10", thing: "absolute inset-px", scene: "absolute inset-0" };
  return (
    <>
      <If when={look().picture}>
        {(picture) => (
          <View class={`overflow-hidden rounded-sm bg-track ${kind() === "scene" ? "h-5 w-8.5" : "size-5"}`}>
            <View class={shown[picture().kind]}>
              <Stack layers={picture().layers} fit={kind() === "thing" ? "contain" : "cover"} at={kind() === "face" ? "top" : "center"} />
            </View>
          </View>
        )}
      </If>
      <If when={look().picture ? undefined : look().color}>
        {(color) => (
          <View class="h-5 w-3 items-center justify-center">
            <View class="size-2.5 rounded-full" style={{ backgroundColor: color() }} />
          </View>
        )}
      </If>
      <If when={!look().picture && !look().color}>
        <Icon
          name={look().icon}
          size="sm"
          class={look().wrong ? "tint-destructive" : props.selected ? "tint-accent" : "tint-faint"}
        />
      </If>
    </>
  );
}

/** A directive that is only shown: what an option does. */
export function Fact(props: { studio: Studio; source: string }): JSX.Element {
  const look = computed(() => glance(props.studio, props.source));
  return (
    <View class="h-6 max-w-72 flex-row items-center gap-1.5 rounded-(--radius-control) bg-muted px-2">
      <Mark studio={props.studio} source={props.source} />
      <Text class={`truncate shrink text-note ${look().wrong ? "text-destructive" : "text-muted-foreground"}`}>{look().words}</Text>
    </View>
  );
}

interface ChipProps {
  visual: Visual;
  /** Where it starts. */
  at: () => number | null;
  source: string;
  onPlace: (bounds: Rect) => void;
}

function Chip(props: ChipProps): JSX.Element {
  const { visual, at } = props;
  const { studio } = visual;
  const look = computed(() => glance(studio, props.source));
  const selected = () => visual.picked() !== null && visual.picked() === at();
  const name = () => directiveTitle(directiveName(props.source));
  /** What a directive of the game's own says begins with its name. */
  const words = () => (look().words.startsWith(name()) ? look().words : pair(name(), look().words));
  const label = () => phrases([words(), look().missing && t("no file yet"), look().wrong && t("not right")]);
  /** What of the library it is about. */
  const item = computed(() => itemIn(studio, props.source));
  const heard = () => item() !== null && HEARD.includes(item()!.kind) && fileOf(studio, item()!) !== null;
  return (
    <View
      class="max-w-full"
      onLayout={({ bounds }) =>
        props.onPlace({ x: bounds.origin.x, y: bounds.origin.y, width: bounds.size.width, height: bounds.size.height })
      }
    >
      <ContextMenu commands={at() === null ? [] : commandsOf(visual, at()!)}>
        {/* What it is about can be looked at or listened to where it stands; its words are the way to its form. */}
        <View
          class={`h-7 max-w-80 flex-row items-center rounded-(--radius-control) border transition-colors duration-120 ${
            selected()
              ? "border-accent bg-chosen"
              : look().wrong
                ? "border-destructive/50 bg-muted hover:bg-hover active:bg-press"
                : look().missing
                  ? "border-dashed border-input hover:bg-hover active:bg-press"
                  : "border-transparent bg-muted hover:bg-hover active:bg-press"
          }`}
        >
          <If when={heard()}>
            <Listen studio={studio} item={item()!} line={props.source} sign={look().icon} class="h-full w-7" />
          </If>
          <If when={!heard() && item() !== null}>
            <Base
              accessibilityLabel={t("Preview %{name}", { name: lookOf(studio, item()!).name })}
              onPress={() => visual.preview(at())}
              class={`group h-full justify-center rounded-(--radius-control) px-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
            >
              <Mark studio={studio} source={props.source} selected={selected()} />
              <If when={look().picture}>
                <View class="absolute inset-y-0 right-1 left-1 items-center justify-center opacity-0 transition-opacity duration-120 group-focus-visible:opacity-100 group-hover:opacity-100">
                  <View class="size-4.5 items-center justify-center rounded-full bg-popover/90">
                    <Icon name="expand" size="xs" class="tint-foreground" />
                  </View>
                </View>
              </If>
              <Tooltip label={t("Preview")} keys="alt+enter" />
            </Base>
          </If>
          <FormBeside
            visual={visual}
            at={at}
            label={label()}
            selected={selected()}
            class={`h-full min-w-0 shrink flex-row items-center gap-1.5 rounded-(--radius-control) pr-2 ${item() === null ? "pl-2" : "pl-1"} ${RING}`}
            onLift={(page) => {
              const start = at();
              if (start !== null) visual.lift(start, page);
            }}
          >
            <If when={item() === null}>
              <Mark studio={studio} source={props.source} selected={selected()} />
            </If>
            <Text class="truncate shrink text-note text-foreground">{look().words}</Text>
            <If when={visual.carried() === null}>
              <Tooltip label={look().missing ? t("%{source}  ·  no file yet", { source: wordsOf(props.source) }) : wordsOf(props.source)} />
            </If>
          </FormBeside>
        </View>
      </ContextMenu>
    </View>
  );
}

/** A row of more cards than this shows the first of them, and every one that something is to be done about. */
const MANY = 5;
const FIRST = 4;

/** The row of the card that is first in it. The others are drawn here and nowhere else. */
export function ChipRow(props: { visual: Visual; host: RichNodeViewProps; class: string }): JSX.Element {
  const { visual, host } = props;
  const { studio } = visual;
  const sources = computed(() => visual.row(host.getPos()) ?? []);
  const long = () => sources().length > MANY;
  const open = signal(false);
  /** The cards that only their number tells of. While something is dragged all are there, to be dropped between. */
  const folded = computed((): readonly number[] => {
    if (!long() || open() || visual.carried() !== null || studio.hand.holding()) return [];
    return sources().flatMap((source, index) => {
      const { missing, wrong } = glance(studio, source);
      return index < FIRST || missing || wrong ? [] : [index];
    });
  });
  // One that the keyboard gets to is seen.
  follow(
    () => {
      const at = host.getPos();
      const picked = visual.picked();
      return at !== null && at !== undefined && picked !== null && folded().includes(picked - at);
    },
    (hidden) => hidden && open.set(true),
  );
  const places: Rect[] = [];
  const row = { at: () => (sources().length > 0 ? host.getPos() : null), cards: () => places.slice(0, sources().length) };
  visual.rows.add(row);
  cleanup(() => visual.rows.delete(row));
  const start = (index: number) => {
    const at = host.getPos();
    return at === null || at === undefined ? null : at + index;
  };
  return (
    <If when={sources().length > 0}>
      <View class={`flex-row flex-wrap gap-1.5 ${props.class}`}>
        <Each of={sources()} key={(_, index) => index}>
          {(source, index) => (
            <If when={!folded().includes(index())}>
              <Chip visual={visual} at={() => start(index())} source={source()} onPlace={(bounds) => (places[index()] = bounds)} />
            </If>
          )}
        </Each>
        <If when={folded().length > 0 || (long() && open())}>
          <Base
            accessibilityLabel={open() ? t("Show fewer cards") : t("Show %{count} more cards", { count: folded().length })}
            onPress={() => open.update((now) => !now)}
            class={`h-7 items-center justify-center rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
          >
            <Text class="text-note font-medium text-muted-foreground tabular-nums">{open() ? t("Fewer") : `+${folded().length}`}</Text>
            <If when={folded().length > 0}>
              <Tooltip label={folded().map((index) => glance(studio, sources()[index] ?? "").words).join("  ·  ")} />
            </If>
          </Base>
        </If>
      </View>
    </If>
  );
}
