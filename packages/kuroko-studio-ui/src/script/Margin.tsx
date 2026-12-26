// What stands in the margin of the page: how far a condition goes, which line is on the stage, and where something new
// can go in. It is a layer over the text, placed by where the blocks are.

import { type Accessor, computed, type JSX, signal, Text, View } from "nsh";
import { Button as Base, Command, Popover as BasePopover } from "nsh/base";

import { Icon, POPUP, POPUP_ROW, RING, Tooltip } from "../ui";
import { t } from "../words";
import { HEARD } from "../library/hearing";
import { type Item, lookOf } from "../library/items";
import { Picture } from "../library/Lift";
import { Hearable } from "../library/Listen";
import type { Studio } from "../studio";
import { type Insert, matching, wrote } from "./insert";
import type { Gap, Visual } from "./visual";

export interface MarginProps {
  visual: Visual;
  /** Changes when the blocks may be somewhere else. */
  laid: Accessor<number>;
}

/** Lines from the first word of a condition to its end, with those of the ones inside it further in. */
export function Guides(props: MarginProps): JSX.Element {
  const lines = computed(() => {
    props.laid();
    props.visual.structure();
    return props.visual.guides();
  });
  return (
    <Each of={lines()} key={(_, index) => index}>
      {(line) => <View class="pointer-events-none absolute w-0.5 bg-input" style={{ left: line().x, top: line().y, height: line().height }} />}
    </Each>
  );
}

/** Below the options of each choice, the way to another one. It is at the same place whatever is chosen. */
export function MoreOptions(props: MarginProps): JSX.Element {
  const { visual } = props;
  const menus = computed(() => {
    props.laid();
    visual.structure();
    return visual.menus();
  });
  return (
    <Each of={menus()} key={(_, index) => index}>
      {(menu) => (
        <Base
          accessibilityLabel={t("Add an option")}
          onPress={() => visual.addOption(menu().last)}
          class={`absolute h-7 flex-row items-center gap-1.5 rounded-(--radius-control) pr-2.5 pl-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
          style={{ left: menu().x, top: menu().y }}
        >
          <Icon name="plus" size="sm" class="tint-faint" />
          <Text class="text-note text-muted-foreground">{t("Add an option")}</Text>
        </Base>
      )}
    </Each>
  );
}

/** How high the first line of a block is, with what is above it. */
const FIRST = 40;
const HEAD = 14;

/** The line that is on the stage. It is there whatever has the keyboard. */
export function Playhead(props: MarginProps & { left: number }): JSX.Element {
  const { visual } = props;
  const y = computed(() => {
    props.laid();
    visual.structure();
    return visual.staged();
  });
  return (
    <If when={y() !== null}>
      <View
        testID="playhead"
        accessible
        role="image"
        accessibilityLabel={t("On the stage now")}
        class="absolute size-3.5"
        style={{ left: props.left, top: y()! + (FIRST - HEAD) / 2 }}
      >
        <Icon name="playhead" size="xs" class="tint-accent" />
        <Tooltip label={t("On the stage now")} placement="right" />
      </View>
    </If>
  );
}

const PLUS = 20;

export interface BetweenProps extends MarginProps {
  left: number;
  /** Where the page ends on the right. */
  right: number;
  /** The place the pointer is near. Without one it is below the block at the caret, for the keyboard. */
  near: Gap | null;
}

/** The way to put something between two blocks: it shows under the pointer, and when the keyboard gets there. */
export function Between(props: BetweenProps): JSX.Element {
  const { visual } = props;
  const open = signal<Gap | null>(null);
  const over = signal(false);
  const below = computed(() => {
    props.laid();
    visual.revision();
    return visual.gapBelow();
  });
  const place = () => open() ?? props.near ?? below();
  const seen = () => open() !== null || props.near !== null;
  return (
    <If when={place()}>
      {(at) => (
        <>
          <If when={open() !== null || over()}>
            <View
              class="pointer-events-none absolute h-0.5 rounded-full bg-accent/50"
              style={{ left: props.left + PLUS + 6, right: props.right, top: at().y - 1 }}
            />
          </If>
          <View class="absolute" style={{ left: props.left, top: at().y - PLUS / 2 }}>
            <BasePopover
              open={open() !== null}
              placement="bottom"
              align="start"
              offset={6}
              accessibilityLabel={t("What to put in")}
              onOpenChange={({ open: now }) => open.set(now ? at() : null)}
              {...POPUP}
              popupClass={`w-88 overflow-hidden ${POPUP.popupClass} p-0`}
              trigger={
                <View
                  role="button"
                  accessibilityLabel={t("Put something in here")}
                  onMouseEnter={() => over.set(true)}
                  onMouseLeave={() => over.set(false)}
                  class={`size-5 items-center justify-center rounded-full border border-input bg-card transition-opacity duration-120 hover:border-accent hover:bg-muted focus-visible:opacity-100 active:bg-press ${RING} ${seen() ? "" : "opacity-0"}`}
                >
                  <Icon name="plus" size="xs" class="tint-muted-foreground" />
                  <Tooltip label={t("Put something in here")} placement="top" />
                </View>
              }
            >
              <If when={open()}>
                {(gap) => (
                  <Inserts
                    visual={visual}
                    onDone={(insert) => {
                      const { at } = gap();
                      open.set(null);
                      if (insert === null) return visual.editor.focus();
                      wrote(visual.studio, insert);
                      visual.insertAt(at, insert.make());
                    }}
                  />
                )}
              </If>
            </BasePopover>
          </View>
        </>
      )}
    </If>
  );
}

/** Everything that `/` offers, to be found by its name. */
function Inserts(props: { visual: Visual; onDone: (insert: Insert | null) => void }): JSX.Element {
  const query = signal("");
  const found = computed(() => matching(props.visual.studio, query(), "story"));
  const of = (id: string) => found().find((insert) => insert.id === id);
  return (
    <Command
      accessibilityLabel={t("What to put in")}
      searchAccessibilityLabel={t("A sound, a choice, somebody")}
      autoFocus
      filterable={false}
      placeholder={t("A sound, a choice, somebody")}
      query={query()}
      items={found().map(({ id, title, group }) => ({ id, label: title, group }))}
      onQueryChange={(event) => query.set(event.query)}
      onCancel={() => props.onDone(null)}
      onSelect={({ id }) => props.onDone(of(id) ?? null)}
      searchBarClass="h-10 flex-row items-center gap-2 border-b border-border px-3"
      searchPrefix={<Icon name="search" size="sm" class="tint-faint" />}
      searchClass="flex-1 self-stretch bg-transparent text-body text-foreground placeholder:text-faint outline-none"
      listClass="max-h-72 p-1"
      groupClass="px-2 pt-2 pb-1 text-note font-medium text-faint"
      itemClass={`${POPUP_ROW} selected:bg-chosen`}
      separator={false}
      empty={<Text class="px-3 py-5 text-center text-body text-muted-foreground">{t("Nothing has these words.")}</Text>}
      renderItem={(item) => (
        // A row may be drawn once more after its place in the list is gone.
        <If when={of(item.id)}>
          {(insert) => (
            <View class="flex-1 flex-row items-center gap-2.5">
              <Sign studio={props.visual.studio} icon={insert().icon} swatch={insert().swatch} item={insert().item} />
              <Text class="shrink-0 text-body text-popover-foreground">{insert().title}</Text>
              <Text class="flex-1 truncate text-right text-note text-faint">{insert().hint}</Text>
              <Heard studio={props.visual.studio} item={insert().item} />
            </View>
          )}
        </If>
      )}
    />
  );
}

/** Plays a sound of the menus. Nothing for anything else. */
export function Heard(props: { studio: Studio; item?: Item }): JSX.Element {
  return <If when={props.item !== undefined && HEARD.includes(props.item.kind) ? props.item : null}>{(item) => <Hearable studio={props.studio} item={item()} />}</If>;
}

/** What something of the menus is known by: a picture of it, its icon, or the color of whom it is about. */
export function Sign(props: { studio: Studio; icon?: Insert["icon"]; swatch?: string; item?: Item }): JSX.Element {
  const look = () => (props.item === undefined ? null : lookOf(props.studio, props.item));
  return (
    <If when={look()?.shape && look()!.layers.length > 0 ? look() : null} else={<Known icon={props.icon} swatch={props.swatch} />}>
      {(look) => <Picture layers={look().layers} icon={look().icon} face={look().shape === "face"} whole={look().shape === "thing"} class="h-6 w-8 rounded-(--radius-control)" />}
    </If>
  );
}

function Known(props: { icon?: Insert["icon"]; swatch?: string }): JSX.Element {
  return (
    <View class="w-8 items-center">
      <If when={props.icon}>{(icon) => <Icon name={icon()} size="sm" class="tint-muted-foreground" />}</If>
      <If when={props.swatch}>{(color) => <View class="size-2.5 rounded-full" style={{ backgroundColor: color() }} />}</If>
    </View>
  );
}
