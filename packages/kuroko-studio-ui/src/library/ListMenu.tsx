// How a list of the library is narrowed and ordered. One button has all of it; what narrows the list stays in sight.

import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { type Command, type Commands, Icon, Menu, MoreButton, RING, Tooltip, Unfound } from "../ui";
import { t, tn, w } from "../words";
import { commandsForAll } from "./commands";
import type { Entry, Filter, Listing, Order } from "./shown";

const FILTERS: readonly { value: Filter; label: string }[] = [
  { value: "all", label: w("Everything") },
  { value: "scene", label: w("Used in this scene") },
  { value: "used", label: w("Used somewhere") },
  { value: "unused", label: w("Used nowhere") },
  { value: "missing", label: w("Still to be made") },
  { value: "pinned", label: w("Pinned") },
  { value: "recent", label: w("Put in lately") },
];
const ORDERS: readonly { value: Order; label: string }[] = [
  { value: "name", label: w("By name") },
  { value: "type", label: w("By file format") },
  { value: "new", label: w("Last imported first") },
];
const SIZES = [
  { value: "small", label: w("Small pictures") },
  { value: "medium", label: w("Medium pictures") },
  { value: "large", label: w("Large pictures") },
] as const;

/** The button with how the list is shown. */
export function ListMenu(props: { studio: Studio; list: Listing; pictured: boolean }): JSX.Element {
  const { studio } = props;
  const { library } = studio;
  const commands = (): Commands => {
    const { order, view, size } = library.habits();
    const choices = (all: readonly Command[], caption: string): Commands => [{ caption }, ...all];
    return [
      ...choices(FILTERS.map(({ value, label }) => ({ label: t(label), checked: props.list.filter() === value, run: () => props.list.filter.set(value) })), t("Show")),
      null,
      ...choices(ORDERS.map(({ value, label }) => ({ label: t(label), checked: order === value, run: () => library.keep({ order: value }) })), t("Order")),
      ...(props.pictured
        ? [
            null,
            ...choices(
              [
                ...SIZES.map(({ value, label }) => ({ label: t(label), checked: view === "grid" && size === value, run: () => library.keep({ view: "grid", size: value }) })),
                { label: t("A line for each"), checked: view === "list", run: () => library.keep({ view: "list" }) },
              ],
              t("Look||of a list"),
            ),
          ]
        : []),
    ];
  };
  return (
    <Menu
      align="end"
      commands={commands()}
      trigger={
        <View
          role="button"
          accessibilityLabel={t("What is listed, and how")}
          class={`size-8 items-center justify-center rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <Icon name="filter" class={props.list.filter() === "all" ? "tint-muted-foreground" : "tint-accent"} />
          <Tooltip label={t("What is listed, and how")} />
        </View>
      }
    />
  );
}

/** What narrows the list, where that is not everything: with the way back. */
export function Narrowed(props: { studio: Studio; list: Listing; class?: string }): JSX.Element {
  const label = () => FILTERS.find(({ value }) => value === props.list.filter())?.label ?? "";
  return (
    <If when={props.list.filter() !== "all"}>
      <View class={`gap-1 ${props.class ?? ""}`}>
        <Base
          accessibilityLabel={t("%{filter}. Show everything", { filter: t(label()) })}
          onPress={() => props.list.filter.set("all")}
          class={`h-7 flex-row items-center gap-1.5 self-start rounded-(--radius-control) bg-chosen pr-1.5 pl-2.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <Text class="text-note font-medium text-foreground">{t(label())}</Text>
          <Icon name="close" size="xs" class="tint-muted-foreground" />
        </Base>
        <If when={props.list.filter() === "unused" && props.studio.snapshot().custom_ui}>
          <Text class="px-0.5 text-note text-pretty text-faint">{t("The screens this game brings itself may use some of them without saying so.")}</Text>
        </If>
      </View>
    </If>
  );
}

/** A list with nothing in it: why, and the way back. */
export function Nothing(props: { list: Listing; onClear: () => void; class?: string }): JSX.Element {
  return (
    <Unfound
      title={props.list.query().trim() === "" ? t("Nothing here is like that.") : t("Nothing is called that.")}
      action={props.list.filter() === "all" ? undefined : t("Show everything")}
      onClear={() => {
        props.list.filter.set("all");
        props.onClear();
      }}
      class={props.class}
    />
  );
}

/** What can be done with several that are chosen. */
export function Several(props: { studio: Studio; list: Listing; entries: readonly Entry[] }): JSX.Element {
  return (
    <View role="group" accessibilityLabel={t("What is chosen")} class="mx-2 mb-2 h-10 flex-row items-center gap-1 rounded-(--radius-control) bg-chosen pr-1 pl-3">
      <Text accessibilityLiveRegion="polite" class="flex-1 text-note font-medium text-foreground">
        {tn(props.entries.length, "1 is chosen", "%{count} are chosen")}
      </Text>
      <MoreButton label={t("What to do with them")} commands={commandsForAll(props.studio, props.entries)} />
      <Base
        accessibilityLabel={t("Choose none")}
        onPress={() => props.list.chosen.set([])}
        class={`size-8 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
      >
        <Icon name="close" size="sm" class="tint-muted-foreground" />
        <Tooltip label={t("Choose none")} />
      </Base>
    </View>
  );
}
