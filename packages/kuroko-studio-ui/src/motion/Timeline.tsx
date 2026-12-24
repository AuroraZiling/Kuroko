import { type GestureResponderEvent, type JSX, type KeyEvent, Scroll, signal, Text, untracked, View, type ViewRef } from "nsh";
import { type Keyframes, spritesOf } from "kuroko-player-ui";

import { SLACK } from "../library/Lift";
import { spaced } from "../library/items";
import type { Studio } from "../studio";
import { ColorInput, Empty, Field, Icon, IconButton, NumberInput, type Option, RING, Select, Switch, Tooltip } from "../ui";
import { t, told } from "../words";
import {
  changed,
  CURVES,
  fromShown,
  GRID,
  keysOf,
  lasting,
  marks,
  said,
  toShown,
  type Track,
  trackOf,
  TRACKS,
  valueAt,
  withKey,
  without,
} from "./tracks";

/** The room at both ends of a lane, so that a key at the end is still whole. */
const EDGE = 14;
/** How far an arrow key moves a key, in milliseconds. */
const NUDGE = 50;
const LABELS = "w-52 shrink-0";

const clock = (ms: number) => `${(ms / 1000).toFixed(2)} s`;

/** The movement that is open, below the page and the stage: a lane for each thing that changes, with its keys. */
export function Timeline(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { motion } = studio;
  return (
    <View class="flex-1" testID="timeline">
      <Bar studio={studio} />
      <If
        when={motion.keyframes()}
        else={
          <Empty
            icon="warning"
            title={t("This movement cannot be read")}
            hint={t("The problems say what is wrong with its file.")}
          />
        }
      >
        {(keyframes) => (
          <View class="flex-1 flex-row border-t border-border">
            <Lanes studio={studio} keyframes={keyframes} />
            <Chosen studio={studio} keyframes={keyframes} />
          </View>
        )}
      </If>
    </View>
  );
}

function Bar(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { motion } = studio;
  const name = () => motion.opened()?.name ?? "";
  const names = (): Option[] => Object.keys(studio.snapshot().animations).map((value) => ({ value, title: spaced(value) }));
  const people = (): Option[] => {
    const scene = motion.scene();
    const there = scene === null ? [] : spritesOf(scene);
    const all = there.map(({ id, name, prop }) => ({ value: id, title: prop ? spaced(name) : name }));
    const who = motion.who();
    const gone = who === "camera" || all.some(({ value }) => value === who);
    return [...all, ...(gone ? [] : [{ value: who, title: studio.character(who)?.name ?? spaced(who) }]), { value: "camera", title: t("The camera") }];
  };
  const change = (made: (now: Keyframes) => Keyframes) => {
    const now = motion.keyframes();
    if (now !== null) motion.write(made(now));
  };
  const there = () => motion.keyframes() !== null;
  return (
    <View role="toolbar" accessibilityLabel={t("Movement")} class="h-12 flex-row items-center gap-2 pr-2 pl-3">
      <Select class="w-44" label={t("Movement")} options={names()} value={name()} onChange={(next) => next !== null && motion.open(next)} />
      <IconButton icon="plus" size="sm" label={t("New movement")} onPress={() => studio.making.set("movement")} />
      <View class="mx-1 h-5 w-px bg-border" />
      <IconButton icon="restart" size="sm" label={t("To the start")} disabled={!there()} onPress={() => motion.seek(0)} />
      <IconButton
        icon={motion.playing() ? "stop" : "play"}
        size="sm"
        label={motion.playing() ? t("Stop the movement") : t("Play the movement")}
        disabled={!there()}
        onPress={() => motion.play()}
      />
      <Text class="w-15 text-note text-muted-foreground tabular-nums" testID="time">{clock(motion.time())}</Text>
      <View class="mx-1 h-5 w-px bg-border" />
      <Text class="text-note text-muted-foreground">{t("Shown on")}</Text>
      <Select class="w-36" label={t("Shown on")} options={people()} value={motion.who()} onChange={(who) => who !== null && motion.who.set(who)} />
      <View class="flex-1" />
      <If when={motion.keyframes()}>
        {(now) => (
          <>
            <Text class="text-note text-muted-foreground">{t("Takes")}</Text>
            <NumberInput
              class="w-24"
              label={t("How long it takes, in seconds")}
              min={GRID / 1000}
              max={600}
              step={0.1}
              value={now().duration_ms / 1000}
              onChange={(seconds) => seconds !== null && change((now) => lasting(now, seconds * 1000))}
            />
            <Text class="mr-2 text-note text-muted-foreground">s</Text>
            <Switch label={t("Repeats")} checked={now().loop ?? false} onChange={(loop) => change((now) => ({ ...now, loop }))} />
          </>
        )}
      </If>
      <View class="mx-1 h-5 w-px bg-border" />
      <IconButton
        icon="trash"
        size="sm"
        label={t("Remove this movement")}
        onPress={() => {
          const gone = name();
          motion.close();
          studio.remove(`animations/${gone}.yaml`, `“${spaced(gone)}”`);
        }}
      />
      <IconButton icon="close" size="sm" label={t("Close the movement")} onPress={() => motion.close()} />
    </View>
  );
}

interface LanesProps {
  studio: Studio;
  keyframes: () => Keyframes;
}

function Lanes(props: LanesProps): JSX.Element {
  const { motion } = props.studio;
  const { keyframes } = props;
  const width = signal(0);
  const length = () => keyframes().duration_ms;
  const at = (ms: number) => EDGE + (ms / length()) * Math.max(0, width() - 2 * EDGE);
  const when = (x: number) => ((x - EDGE) / Math.max(1, width() - 2 * EDGE)) * length();
  const tracks = () => TRACKS.filter((track) => track.camera || motion.who() !== "camera");
  /** Goes along the lanes with the pointer, from a press on. */
  let left = 0;
  const seek = ({ pageX }: GestureResponderEvent) => motion.seek(when(pageX - left));
  const along = {
    onStartShouldSetResponder: () => true,
    onResponderTerminationRequest: () => false,
    onResponderGrant: (event: GestureResponderEvent) => {
      left = event.pageX - event.locationX;
      seek(event);
      return true;
    },
    onResponderMove: seek,
  } as object;
  const keys = (event: KeyEvent) => {
    const by = event.modifiers.shift ? GRID : NUDGE;
    if (event.key === "ArrowLeft") motion.seek(untracked(motion.time) - by);
    else if (event.key === "ArrowRight") motion.seek(untracked(motion.time) + by);
    else if (event.key === "Home") motion.seek(0);
    else if (event.key === "End") motion.seek(length());
    else if (event.key === " ") motion.play();
  };
  return (
    <Scroll class="min-w-0 flex-1">
      <View class="pb-3">
        <View class="h-8 flex-row">
          <View class={LABELS} />
          <View
            focusable
            role="adjustable"
            accessibilityLabel={t("Moment")}
            accessibilityValue={{ min: 0, max: length() / 1000, now: motion.time() / 1000, text: clock(motion.time()) }}
            class={`flex-1 cursor-pointer rounded-sm ${RING}`}
            onLayout={({ bounds }) => width.set(bounds.size.width)}
            onKeyDown={keys}
            {...along}
          >
            <Each of={marks(length())} key={(mark) => mark}>
              {(mark) => (
                <View class="pointer-events-none absolute inset-y-0" style={{ left: at(mark()) }}>
                  <View class="absolute bottom-0 h-1.5 w-px bg-input" />
                  <Text class="absolute bottom-2 -left-5 w-10 text-center text-note text-faint tabular-nums">{`${mark() / 1000}`}</Text>
                </View>
              )}
            </Each>
          </View>
        </View>
        <Each of={tracks()} key={({ name }) => name}>
          {(track) => <Lane studio={props.studio} track={track()} keyframes={keyframes} at={at} when={when} along={along} />}
        </Each>
        {/* Where the stage is: over every lane, and in nobody's way. */}
        <View class="pointer-events-none absolute inset-y-0 right-0 left-52">
          <View class="absolute inset-y-0 w-px bg-accent" style={{ left: at(motion.time()) }}>
            <View class="absolute top-6 -left-1 size-2.25 rounded-full bg-accent" />
          </View>
        </View>
      </View>
    </Scroll>
  );
}

interface LaneProps extends LanesProps {
  track: Track;
  /** Where a moment is on the lane, and which moment is at a place of it. */
  at: (ms: number) => number;
  when: (x: number) => number;
  /** What makes a view one to go along. */
  along: object;
}

function Lane(props: LaneProps): JSX.Element {
  const { motion } = props.studio;
  const { track, keyframes } = props;
  const keys = () => keysOf(keyframes(), track.name);
  const add = () => {
    const made = withKey(keyframes(), track.name, motion.time());
    if (made.keyframes !== keyframes()) motion.write(made.keyframes);
    motion.chosen.set({ track: track.name, index: made.index });
  };
  return (
    <View class="h-9 flex-row border-t border-border">
      <View class={`${LABELS} flex-row items-center gap-1 pr-1 pl-4`}>
        <Text class={`flex-1 truncate text-body ${keys().length > 0 ? "text-foreground" : "text-muted-foreground"}`}>{t(track.title)}</Text>
        <Text class="text-note text-faint tabular-nums">
          {keys().length === 0 ? "" : said(track, valueAt(keyframes(), track.name, motion.time()))}
        </Text>
        <IconButton icon="plus" size="sm" label={t("New key: %{title}", { title: t(track.title) })} onPress={add} />
      </View>
      <View class="flex-1" {...props.along}>
        <If when={keys().length > 0}>
          <View
            class="pointer-events-none absolute top-1/2 h-px bg-input"
            style={{ left: props.at(0), width: props.at(keys().at(-1)!.at) - props.at(0) }}
          />
        </If>
        <Each of={keys().map((_, index) => index)} key={(index) => index}>
          {(index) => <Point {...props} index={index()} />}
        </Each>
      </View>
    </View>
  );
}

/** A key of a lane. It is dragged along it, or moved with the arrow keys. */
function Point(props: LaneProps & { index: number }): JSX.Element {
  const { motion } = props.studio;
  const { track, keyframes, index } = props;
  const key = () => keysOf(keyframes(), track.name)[index] ?? { at: 0, value: track.rest, ease: "linear" };
  const chosen = () => motion.chosen()?.track === track.name && motion.chosen()?.index === index;
  let ref: ViewRef | null = null;
  const choose = () => {
    motion.chosen.set({ track: track.name, index });
    motion.seek(key().at);
    // The arrow keys move it from here on.
    ref?.focus();
  };
  // It takes the pointer from the lane it is on, which would go along with it.
  let from = { x: 0, at: 0, moved: false };
  const drag = {
    onStartShouldSetResponder: () => true,
    onResponderTerminationRequest: () => false,
    onResponderGrant: ({ pageX }: GestureResponderEvent) => {
      from = { x: pageX, at: key().at, moved: false };
      return true;
    },
    onResponderMove: ({ pageX }: GestureResponderEvent) => {
      if (index === 0 || (!from.moved && Math.abs(pageX - from.x) <= SLACK)) return;
      if (!from.moved) choose();
      from.moved = true;
      motion.sketch(changed(keyframes(), track.name, index, { at: props.when(props.at(from.at) + pageX - from.x) }));
      motion.seek(key().at);
    },
    onResponderRelease: () => {
      if (from.moved && key().at !== from.at) motion.write(keyframes());
      else motion.forget();
    },
    onResponderTerminate: () => motion.forget(),
  } as object;
  const keys = (event: KeyEvent) => {
    const by = event.modifiers.shift ? GRID : NUDGE;
    const step = { ArrowLeft: -by, ArrowRight: by }[event.key];
    if (event.key === "Enter" || event.key === " ") return choose();
    if (step !== undefined && index > 0) {
      const next = changed(keyframes(), track.name, index, { at: key().at + step });
      if (keysOf(next, track.name)[index]!.at !== key().at) motion.write(next);
      motion.seek(key().at);
    } else if ((event.key === "Delete" || event.key === "Backspace") && motion.spare(index)) {
      motion.chosen.set(null);
      motion.write(without(keyframes(), track.name, index));
    }
  };
  const name = () => t("%{title}, %{value} at %{time}", { title: t(track.title), value: said(track, key().value), time: clock(key().at) });
  return (
    <View
      class={`absolute inset-y-0 w-5 justify-center ${index === 0 ? "" : "cursor-ew-resize"}`}
      style={{ left: props.at(key().at) - 10 }}
      {...drag}
    >
      <View
        focusable
        role="button"
        ref={(view) => {
          ref = view;
        }}
        accessibilityLabel={name()}
        accessibilityHint={index === 0 ? undefined : t("The arrow keys move it, Delete removes it")}
        accessibilityState={{ selected: chosen() }}
        onPress={choose}
        onKeyDown={keys}
        class={`size-5 items-center justify-center rounded-sm ${RING}`}
      >
        <View
          class={`size-2.75 rotate-45 rounded-[2px] border transition-colors duration-120 ${chosen() ? "border-accent bg-accent" : "border-muted-foreground bg-panel hover:bg-hover"}`}
          style={track.name === "tint" && !chosen() ? { backgroundColor: String(key().value) } : {}}
        />
        <Tooltip label={name()} />
      </View>
    </View>
  );
}

/** The key that is chosen: what it says, when, and how it is come to. */
function Chosen(props: LanesProps): JSX.Element {
  const { motion } = props.studio;
  const { keyframes } = props;
  const chosen = () => {
    const now = motion.chosen();
    return now !== null && keysOf(keyframes(), now.track)[now.index] !== undefined ? now : null;
  };
  return (
    <View class="w-80 border-l border-border">
      <If
        when={chosen()}
        else={
          <View class="flex-1 items-center justify-center gap-2 p-6">
            <Icon name="move" class="tint-faint" />
            <Text class="text-center text-note text-pretty text-muted-foreground">
              {t("A key says what something is at a moment. Choose one to change it, or press a plus to make one where the line is.")}
            </Text>
          </View>
        }
      >
        {(now) => {
          const track = () => trackOf(now().track);
          const key = () => keysOf(keyframes(), now().track)[now().index]!;
          const change = (change: { at?: number; value?: number | string; ease?: string }) => {
            motion.write(changed(keyframes(), now().track, now().index, change));
            motion.seek(key().at);
          };
          return (
            <Scroll class="flex-1">
              <View class="gap-3 p-4">
                <View class="flex-row items-center">
                  <Text role="header" class="flex-1 text-body font-semibold text-foreground">{t(track().title)}</Text>
                  <IconButton
                    icon={now().index === 0 ? "restart" : "trash"}
                    size="sm"
                    label={now().index === 0 ? t("Start with what changes nothing") : t("Remove this key")}
                    disabled={!motion.spare(now().index)}
                    onPress={() => {
                      const { track, index } = now();
                      if (index > 0) motion.chosen.set(null);
                      motion.write(without(keyframes(), track, index));
                    }}
                  />
                </View>
                <Field layout="row" label={track().name === "tint" ? t("Color") : track().sign === "°" ? t("Value, in degrees") : t("Value, in percent")}>
                  <If
                    when={track().name !== "tint"}
                    else={<ColorInput label={t("Color")} value={String(key().value)} onChange={(value) => change({ value })} />}
                  >
                    <NumberInput
                      label={t("Value")}
                      min={track().min}
                      max={track().max}
                      step={track().step}
                      value={toShown(track(), Number(key().value))}
                      onChange={(shown) => shown !== null && change({ value: fromShown(track(), shown) })}
                    />
                  </If>
                </Field>
                <If when={now().index > 0}>
                  <Field layout="row" label={t("At, in seconds")}>
                    <NumberInput
                      label={t("At, in seconds")}
                      min={0}
                      max={keyframes().duration_ms / 1000}
                      step={0.05}
                      value={key().at / 1000}
                      onChange={(seconds) => seconds !== null && change({ at: seconds * 1000 })}
                    />
                  </Field>
                  <Field layout="row" label={t("Pace up to it")}>
                    <Select label={t("Pace up to it")} options={told(CURVES)} value={key().ease} onChange={(ease) => ease !== null && change({ ease })} />
                  </Field>
                </If>
              </View>
            </Scroll>
          );
        }}
      </If>
    </View>
  );
}
