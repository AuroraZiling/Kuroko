// The ways into the script from a list, besides dragging: a button over what is listed, Enter on it, and what a press
// shows of it first.

import { inputModality, type JSX, signal, Text, untracked, View } from "nsh";
import { Button as Base, Popover } from "nsh/base";

import type { Studio } from "../studio";
import { Button, IconButton, POPUP, RING, Tooltip } from "../ui";
import { t } from "../words";
import type { Item } from "./items";

/** `Insert`, or `Replace` where something of its kind is there already. */
const verb = (studio: Studio, item: Item): string => (studio.hand.aim(item).does === "replace" ? t("Replace") : t("Insert"));

export interface PuttingProps {
  studio: Studio;
  item: Item;
}

/** Something of a list, with the button that puts it in over it: under the pointer, and at the keyboard's focus. */
export function Puttable(props: PuttingProps & { off?: boolean; class?: string; buttonClass: string; children: JSX.Element }): JSX.Element {
  const over = signal(false);
  const focused = signal(false);
  return (
    <View
      class={`relative ${props.class ?? ""}`}
      onMouseEnter={() => over.set(true)}
      onMouseLeave={() => over.set(false)}
      // A press gives it the focus as well, and nobody goes on by the keyboard.
      onFocusIn={() => focused.set(untracked(inputModality) !== "pointer")}
      onFocusOut={() => focused.set(false)}
    >
      {props.children}
      <If when={!props.off && (over() || focused()) && !props.studio.hand.holding()}>
        <View class={`absolute ${props.buttonClass}`}>
          <Quick studio={props.studio} item={props.item} />
        </View>
      </If>
    </View>
  );
}

function Quick(props: PuttingProps): JSX.Element {
  const { hand } = props.studio;
  const aim = () => hand.aim(props.item);
  return (
    <Base
      // Enter on what it is about does the same.
      focusable={false}
      disabled={aim().does === "nothing"}
      accessibilityLabel={`${verb(props.studio, props.item)}. ${aim().says}`}
      onPress={() => hand.put(props.item)}
      class="h-6.5 items-center justify-center rounded-(--radius-control) border border-input bg-popover px-2 shadow-sm transition-colors duration-120 hover:border-accent hover:bg-muted active:bg-press disabled:opacity-60"
    >
      <Text class="text-note font-medium text-popover-foreground">{verb(props.studio, props.item)}</Text>
      <Tooltip label={aim().says} placement="right" />
    </Base>
  );
}

/** For a grid of `columns` in a list that is `width` wide: how much of it is right of its thing at `index`. */
export const beyondOf = (index: number, columns: number, width: number): number => ((columns - 1 - (index % columns)) * width) / columns;

/** Where it would go, and the button that puts it there. */
export function Destination(props: PuttingProps & { first?: boolean; onDone?: () => void }): JSX.Element {
  const { hand } = props.studio;
  const aim = () => hand.aim(props.item);
  return (
    <View class="gap-2">
      <Text class="text-note text-pretty text-muted-foreground">{aim().says}</Text>
      <Button
        variant="primary"
        size="sm"
        icon={aim().does === "replace" ? undefined : "plus"}
        class="self-start"
        focused={props.first}
        disabled={aim().does === "nothing"}
        onPress={() => {
          props.onDone?.();
          hand.put(props.item);
        }}
      >
        {verb(props.studio, props.item)}
      </Button>
    </View>
  );
}

export interface PeekProps extends PuttingProps {
  title: string;
  /** What it is, or what it is to be. */
  detail: string;
  label: string;
  hint?: string;
  selected?: boolean;
  /** How the thing in the list looks. */
  class: string;
  /** How much of the list is right of it, in points: what it shows is beside the list and covers none of the others. */
  beyond?: number;
  children: JSX.Element;
  /** It, large. */
  picture?: JSX.Element;
  /** Shows it as large as the window: a double click, Space, and a button beside it. */
  onPreview?: () => void;
}

/** Something of a list whose press shows it large, beside the list. Nothing is written until its button is pressed. */
export function Peek(props: PeekProps): JSX.Element {
  const { studio } = props;
  const open = signal(false);
  const preview = () => {
    open.set(false);
    props.onPreview?.();
  };
  return (
    <Popover
      accessibilityLabel={t("%{name}, large", { name: props.title })}
      open={open() && !studio.hand.holding()}
      placement="right"
      align="start"
      offset={10 + (props.beyond ?? 0)}
      onOpenChange={({ open: now }) => open.set(now)}
      {...POPUP}
      popupClass={`${POPUP.popupClass} w-88 p-3`}
      trigger={
        <View
          accessibilityLabel={props.label}
          accessibilityHint={props.hint}
          accessibilityState={props.selected === undefined ? undefined : { selected: props.selected }}
          captureKeys={["Enter", ...(props.onPreview ? ["space"] : [])]}
          onKeyDown={({ key, repeat }) => {
            if (repeat) return;
            if (key === "Enter") studio.hand.put(props.item);
            if (key === " ") props.onPreview?.();
          }}
          onPress={({ clickCount }) => {
            if (clickCount === 2) preview();
          }}
          class={`${props.class} ${RING}`}
        >
          {props.children}
        </View>
      }
    >
      <View class="gap-3">
        {props.picture}
        <View class="flex-row items-start gap-2">
          <View class="min-w-0 flex-1 gap-0.5">
            <Text class="text-body font-semibold text-popover-foreground">{props.title}</Text>
            <Text class="text-note text-pretty text-faint">{props.detail}</Text>
          </View>
          <If when={props.onPreview}>
            <IconButton size="sm" icon="expand" label={t("Preview")} keys="space" onPress={preview} />
          </If>
        </View>
        <Destination studio={studio} item={props.item} first onDone={() => open.set(false)} />
      </View>
    </Popover>
  );
}
