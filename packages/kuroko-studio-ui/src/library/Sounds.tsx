import { type JSX, resource, Text, View } from "nsh";


import type { Studio } from "../studio";
import { ContextMenu, Icon, IconButton, MoreButton, RING, Tooltip } from "../ui";
import { phrases } from "../wording";
import { t } from "../words";
import { commandsFor } from "./commands";
import { bring, FileDrop, Shelf } from "./Files";
import { hear } from "./hearing";
import { FILES, type Item, SOUNDS, spaced } from "./items";
import { howOf, Lift } from "./Lift";
import { Puttable } from "./Putting";
import { type Entry, idOf } from "./shown";
import { clock } from "./Transport";

/** Everything the script plays. One that is pressed is heard. */
export function Sounds(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const list = studio.library.list("sound");
  return (
    <Shelf studio={studio} title={t("Sound")} list={list} pictured={false} kinds={SOUNDS}>
      {(entries) => (
        <View class="grid grid-cols-1 gap-x-3 gap-y-0.5 px-1 pb-1 @min-[760px]:grid-cols-2">
          <Each of={entries()} key={({ key }) => key}>
            {(entry) => (
              <Sound
                studio={studio}
                entry={entry()}
                among={() => entries()}
                chosen={list.chosen().includes(idOf(entry()))}
                onChoose={(how) => list.choose(entry(), SOUNDS, how)}
              />
            )}
          </Each>
        </View>
      )}
    </Shelf>
  );
}

export interface SoundProps {
  studio: Studio;
  entry: Entry;
  /** Those around it, to go through. */
  among?: () => readonly Entry[];
  /** There is no room for the button with what can be done: that is in the menu of the right button. */
  small?: boolean;
  chosen?: boolean;
  /** It can be one of several that something is done with: a press with Ctrl or Shift. */
  onChoose?: (how: "too" | "through") => void;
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
  const among = () => props.among?.() ?? [props.entry];
  const toggle = () => void hear(studio, item(), { among });
  const press = () => {
    if (file() === null) return void bring(studio, props.entry.kind, props.entry.key);
    // A noise is heard again as often as it is pressed; its button ends it.
    if (props.entry.kind === "se") hear(studio, item(), { again: true, among });
    else toggle();
  };
  const preview = () => (file() === null ? studio.viewer.show(item(), among) : toggle());
  const time = () => {
    const whole = length();
    if (whole === null || whole === undefined) return "";
    const end = clock(Math.max(1, Math.round(whole)));
    return heard() ? `${clock(Math.min(listener.position(), whole))} / ${end}` : end;
  };
  return (
    <FileDrop
      class="rounded-(--radius-control)"
      over="bg-chosen"
      onFiles={([file]) => file && void studio.replaceAsset(props.entry.kind, props.entry.key, file)}
    >
      <ContextMenu commands={commandsFor(studio, props.entry, among)}>
        <View class={`flex-row items-center gap-1 rounded-(--radius-control) pl-1 transition-colors duration-120 ${heard() ? "bg-chosen" : props.chosen ? "bg-selected" : "hover:bg-hover"}`}>
          <If
            when={file()}
            else={
              <View class="size-7 items-center justify-center rounded-(--radius-control) border border-dashed border-input">
                <Icon name={FILES[props.entry.kind].icon} size="sm" class="tint-faint" />
              </View>
            }
          >
            {() => (
              <IconButton
                size="sm"
                icon={heard() ? "stop" : "play"}
                label={heard() ? t("Stop %{name}", { name: name() }) : t("Listen to %{name}", { name: name() })}
                pressed={heard()}
                placement="right"
                onPress={toggle}
              />
            )}
          </If>
          <Puttable studio={studio} item={item()} class="min-w-0 flex-1" buttonClass="top-1.25 right-1">
            <Lift enters studio={studio} item={item()} onPreview={preview}>
              <View
                role="button"
                accessibilityLabel={phrases([name(), file() === null ? t("still to be made") : time()])}
                accessibilityHint={file() === null ? undefined : t("Plays it. Enter puts it in at this line")}
                accessibilityState={props.onChoose ? { selected: props.chosen } : undefined}
                onPress={(event) => {
                  const how = howOf(event);
                  if (props.onChoose && how !== "alone") props.onChoose(how);
                  else press();
                }}
                class={`h-9 flex-row items-center gap-2 rounded-(--radius-control) px-1.5 active:bg-press ${RING}`}
              >
                <Text class={`min-w-0 truncate text-body ${file() === null ? "shrink text-muted-foreground" : "flex-1 text-foreground"}`}>{name()}</Text>
                <If when={file() === null} else={<Text class="text-note text-faint tabular-nums">{time()}</Text>}>
                  <Text class="min-w-0 flex-1 truncate text-right text-note text-faint">
                    {props.entry.missing?.description ?? t("still to be made")}
                  </Text>
                  <Tooltip label={t("Still to be made. Drop its file here")} placement="right" />
                </If>
              </View>
            </Lift>
          </Puttable>
          <If when={!props.small}>
            <MoreButton label={t("What to do with %{name}", { name: name() })} commands={commandsFor(studio, props.entry, among)} />
          </If>
        </View>
      </ContextMenu>
    </FileDrop>
  );
}
