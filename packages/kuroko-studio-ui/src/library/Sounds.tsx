import { cleanup, effect, type JSX, resource, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { ContextMenu, Icon, IconButton, RING, Tooltip } from "../ui";
import { t } from "../words";
import { commandsFor, type Entry, FileDrop, Shelf } from "./Files";
import { FILES, type Item, type SoundKind, spaced } from "./items";
import { Lift } from "./Lift";

const KINDS: readonly SoundKind[] = ["bgm", "bgs", "se", "voice"];

/** How often the time moves on, in milliseconds. */
const TICK = 200;

/** `1:24`. What is shorter than a second still takes one. */
const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

/** Everything the script plays. */
export function Sounds(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  // It is heard where it is looked at.
  cleanup(() => studio.listener.stop());
  effect(() => {
    if (studio.view() !== "write" || studio.section() !== "sound") studio.listener.stop();
  });
  return (
    <Shelf studio={studio} title={t("Sound")} hint={t("Drag one to the script or the stage.")} kinds={KINDS}>
      {(entries) => (
        <View class="gap-0.5 px-1 pb-1">
          <Each of={entries()} key={({ key }) => key}>
            {(entry) => <Sound studio={studio} entry={entry()} />}
          </Each>
        </View>
      )}
    </Shelf>
  );
}

function Sound(props: { studio: Studio; entry: Entry }): JSX.Element {
  const { studio } = props;
  const { hand, listener } = studio;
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
    if (!heard()) return passed.set(0);
    const start = performance.now();
    const tick = setInterval(() => passed.set((performance.now() - start) / 1000), TICK);
    cleanup(() => clearInterval(tick));
  });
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
          <Lift studio={studio} item={item()} class="min-w-0 flex-1">
            <Base
              accessibilityLabel={[name(), file() === null ? t("still to be made") : time()].filter(Boolean).join(", ")}
              accessibilityHint={t("Puts it in at this line")}
              onPress={() => hand.put(item())}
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
        </View>
      </ContextMenu>
    </FileDrop>
  );
}
