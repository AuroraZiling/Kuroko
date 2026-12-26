import { type GestureResponderEvent, type JSX, Overlay, type PressEvent, Text, View } from "nsh";
import type { Layer } from "kuroko-player-ui";

import type { Studio } from "../studio";
import { Icon, type IconName } from "../ui";
import type { Point } from "./hand";
import { type Item, lookOf } from "./items";
import { broughtUp, idOf } from "./shown";
import { Stack } from "./Stack";

/** The pointer has moved, and not only pressed. */
export const SLACK = 4;

export interface LiftProps {
  /** Takes it up. */
  onLift: (page: Point) => void;
  onCarry: (page: Point) => void;
  onLetGo: () => void;
}

/** What a press on something that can be chosen does, by the keys that are held. */
export type How = "alone" | "too" | "through";
export const howOf = ({ modifiers: { shift, platform, control } }: PressEvent): How => (shift ? "through" : platform || control ? "too" : "alone");

/** What makes a view one that can be dragged. A press on it stays a press. */
export function lifted({ onLift, onCarry, onLetGo }: LiftProps): object {
  return {
    onMoveShouldSetResponder: (_: unknown, { dx, dy }: { dx: number; dy: number }) => Math.hypot(dx, dy) > SLACK,
    onResponderTerminationRequest: () => false,
    onResponderGrant: ({ pageX, pageY }: GestureResponderEvent) => {
      onLift({ x: pageX, y: pageY });
      return true;
    },
    onResponderMove: ({ pageX, pageY }: GestureResponderEvent) => onCarry({ x: pageX, y: pageY }),
    onResponderRelease: onLetGo,
    onResponderTerminate: onLetGo,
  };
}

export interface LiftedProps {
  studio: Studio;
  item: Item;
  /** Enter on what is in it puts it in at once, whatever a press does. */
  enters?: boolean;
  /** What Space on it does, for that. */
  onPreview?: () => void;
  class?: string;
  children: JSX.Element;
}

/** Something of the game that can be dragged into the script and onto the stage. */
export function Lift(props: LiftedProps): JSX.Element {
  const { hand } = props.studio;
  const drag = lifted({
    onLift: (page) => hand.lift(props.item, page),
    onCarry: (page) => hand.carry(page),
    onLetGo: () => hand.letGo(),
  });
  return (
    <View
      ref={broughtUp(props.studio.library, () => idOf(props.item))}
      class={props.class}
      captureKeys={props.enters ? ["Enter", ...(props.onPreview ? ["space"] : [])] : "none"}
      onKeyDown={({ key, repeat }) => {
        if (!props.enters || repeat) return;
        if (key === "Enter") hand.put(props.item);
        if (key === " ") props.onPreview?.();
      }}
      {...drag}
    >
      {props.children}
    </View>
  );
}

export interface PictureProps {
  layers: readonly Layer[];
  icon: IconName;
  /** It is somebody's, whose face is at the top. */
  face?: boolean;
  /** Nothing of it is cut off. */
  whole?: boolean;
  class: string;
}

/** A picture of the game, or its sign where it has none. */
export function Picture(props: PictureProps): JSX.Element {
  return (
    <View class={`overflow-hidden ${props.layers.length > 0 ? "bg-muted" : "items-center justify-center bg-track"} ${props.class}`}>
      <View class={`absolute ${props.whole ? "inset-1" : "inset-0"}`}>
        <Stack layers={props.layers} fit={props.whole ? "contain" : "cover"} at={props.face ? "top" : "center"} />
      </View>
      <If when={props.layers.length === 0}>
        <Icon name={props.icon} class="tint-faint" />
      </If>
    </View>
  );
}

/** What is in the hand, at the pointer: how it looks, and what letting go would do. */
export function Held(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <If when={studio.hand.held()}>
      {(held) => {
        const look = lookOf(studio, held().item);
        const landing = () => held().landing;
        return (
          <Overlay anchor={{ x: held().x, y: held().y }} placement="right" align="start" offset={14} style={{ pointerEvents: "none" }}>
            <View
              testID="held"
              class="max-w-80 flex-row items-center gap-2.5 rounded-(--radius-card) border border-border bg-popover p-1.5 shadow-lg"
            >
              <If when={!landing()?.drawn}>
                <Picture
                  layers={look.layers}
                  icon={look.icon}
                  face={look.shape === "face"}
                  whole={look.shape === "thing"}
                  class={`rounded-(--radius-control) ${look.shape === "scene" ? "h-13.5 w-24" : look.shape ? "size-13.5" : "size-9"}`}
                />
              </If>
              <View class="shrink gap-0.5 pr-2 pl-1">
                <Text class="truncate text-body font-medium text-popover-foreground">{look.name}</Text>
                <If when={landing()?.says}>
                  {(says) => <Text class={`text-note ${landing()?.lands ? "text-muted-foreground" : "text-warning"}`}>{says()}</Text>}
                </If>
              </View>
            </View>
          </Overlay>
        );
      }}
    </If>
  );
}
