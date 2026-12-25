import { cleanup, effect, type JSX, resource, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { ContextMenu, Icon, IconButton, MoreButton, RING, Tooltip } from "../ui";
import { phrases } from "../wording";
import { t } from "../words";
import { bring, commandsFor, type Entry, FileDrop, Shelf } from "./Files";
import { FILES, type Item, SOUNDS, spaced } from "./items";
import { Lift } from "./Lift";
import { Puttable } from "./Putting";

/** How often the time moves on, in milliseconds. */
const TICK = 200;

/** `1:24`. What is shorter than a second still takes one. */
const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

/** Everything the script plays. One that is pressed is heard. */
export function Sounds(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <Shelf studio={studio} title={t("Sound")} kinds={SOUNDS}>
      {(entries) => (
        <View class="grid grid-cols-1 gap-x-3 gap-y-0.5 px-1 pb-1 @min-[760px]:grid-cols-2">
          <Each of={entries()} key={({ key }) => key}>
            {(entry) => <Sound studio={studio} entry={entry()} />}
          </Each>
        </View>
      )}
    </Shelf>
  );
}

export interface SoundProps {
  studio: Studio;
  entry: Entry;
  /** There is no room for the button with what can be done: that is in the menu of the right button. */
  small?: boolean;
}

/** A sound: how long it is, or what it is to be. */
export function Sound(props: SoundProps): JSX.Element {
  const { studio } = props;
  const { listener } = studio;
  const item = (): Item => ({ kind: props.entry.kind, key: props.entry.key });
  const name = () => spaced(props.entry.key);
  const file = () => props.entry.file;
  const heard = () => file() !== null && listener.heard() === file();
  // Another file in its place has another address.
  const length = resource(
    () => file() && studio.url(file()!),
    () => listener.length(file()!),
  );
  const passed = signal(0);
  effect(() => {
    if (!heard()) return;
    const start = performance.now();
    const go = () => passed.set((performance.now() - start) / 1000);
    queueMicrotask(go);
    const tick = setInterval(go, TICK);
    cleanup(() => clearInterval(tick));
  });
  const press = () => {
    if (file() === null) return void bring(studio, props.entry.kind, props.entry.key);
    listener.toggle(file()!);
  };
  const time = () => {
    const whole = length();
    if (whole === null || whole === undefined) return "";
    const end = clock(Math.max(1, Math.round(whole)));
    return heard() ? `${clock(Math.min(passed(), whole))} / ${end}` : end;
  };
  return (
    <FileDrop
      class="rounded-(--radius-control)"
      over="bg-chosen"
      onFiles={(files) => files[0] && studio.importAsset(props.entry.kind, props.entry.key, files[0])}
    >
      <ContextMenu commands={commandsFor(studio, props.entry)}>
        <View class={`flex-row items-center gap-1 rounded-(--radius-control) pl-1 transition-colors duration-120 ${heard() ? "bg-chosen" : "hover:bg-hover"}`}>
          <If
            when={file()}
            else={
              <View class="size-7 items-center justify-center rounded-(--radius-control) border border-dashed border-input">
                <Icon name={FILES[props.entry.kind].icon} size="sm" class="tint-faint" />
              </View>
            }
          >
            {(file) => (
              <IconButton
                size="sm"
                icon={heard() ? "stop" : "play"}
                label={heard() ? t("Stop %{name}", { name: name() }) : t("Listen to %{name}", { name: name() })}
                pressed={heard()}
                placement="right"
                onPress={() => listener.toggle(file())}
              />
            )}
          </If>
          <Puttable studio={studio} item={item()} class="min-w-0 flex-1" buttonClass="top-1.25 right-1">
          <Lift enters studio={studio} item={item()}>
            <Base
              accessibilityLabel={phrases([name(), file() === null ? t("still to be made") : time()])}
              accessibilityHint={file() === null ? undefined : t("Plays it. Enter puts it in at this line")}
              onPress={press}
              class={`h-9 flex-row items-center gap-2 rounded-(--radius-control) px-1.5 active:bg-press ${RING}`}
            >
              <Text class={`min-w-0 truncate text-body ${file() === null ? "shrink text-muted-foreground" : "flex-1 text-foreground"}`}>{name()}</Text>
              <If when={file() === null} else={<Text class="text-note text-faint tabular-nums">{time()}</Text>}>
                <Text class="min-w-0 flex-1 truncate text-right text-note text-faint">
                  {props.entry.missing?.description ?? t("still to be made")}
                </Text>
                <Tooltip label={t("Still to be made. Drop its file here")} placement="right" />
              </If>
            </Base>
          </Lift>
          </Puttable>
          <If when={!props.small}>
            <MoreButton label={t("What to do with %{name}", { name: name() })} commands={commandsFor(studio, props.entry)} />
          </If>
        </View>
      </ContextMenu>
    </FileDrop>
  );
}
