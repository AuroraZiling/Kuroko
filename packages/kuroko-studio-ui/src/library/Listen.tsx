import { computed, type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { Icon, IconButton, type IconName, RING, Tooltip } from "../ui";
import { t } from "../words";
import { reveal } from "./commands";
import { fileOf, hear } from "./hearing";
import { type Item, spaced } from "./items";
import { othersOf } from "./trying";

export interface ListenProps {
  studio: Studio;
  item: Item;
  /** The line of the script that plays it: it repeats as that says. */
  line?: string;
  /** Its sign while the pointer is somewhere else: what it is, and not that it can be heard. */
  sign?: IconName;
  class?: string;
}

/** Plays a sound of the game where it is used, and stops it. A sound effect is played once more by each press. */
export function Listen(props: ListenProps): JSX.Element {
  const { studio } = props;
  const file = computed(() => fileOf(studio, props.item));
  const heard = () => file() !== null && studio.listener.heard() === file();
  const again = () => props.item.kind === "se";
  const stops = () => heard() && !again();
  const label = () => {
    const values = { name: spaced(props.item.key) };
    return stops() ? t("Stop %{name}", values) : t("Listen to %{name}", values);
  };
  return (
    <Base
      accessibilityLabel={label()}
      accessibilityState={{ selected: heard() }}
      onPress={() => hear(studio, props.item, { again: again(), line: props.line, among: () => othersOf(studio, props.item) })}
      class={`group items-center justify-center rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press ${props.class ?? "size-7"} ${heard() ? "bg-chosen" : ""} ${RING}`}
    >
      <If when={heard() ? undefined : props.sign} else={<Icon name={stops() ? "stop" : "play"} size="sm" class={heard() ? "tint-accent" : "tint-muted-foreground"} />}>
        {(sign) => (
          <>
            <View class="group-focus-visible:opacity-0 group-hover:opacity-0">
              <Icon name={sign()} size="sm" class="tint-faint" />
            </View>
            <View class="absolute inset-0 items-center justify-center opacity-0 group-focus-visible:opacity-100 group-hover:opacity-100">
              <Icon name="play" size="sm" class="tint-muted-foreground" />
            </View>
          </>
        )}
      </If>
      <Tooltip label={label()} />
    </Base>
  );
}

/** The file of a sound, and the way to it in the file manager. Nothing where there is none yet. */
export function ItsFile(props: { studio: Studio; item: Item }): JSX.Element {
  const file = () => fileOf(props.studio, props.item);
  return (
    <If when={file()}>
      {(there) => (
        <View class="h-7 flex-row items-center gap-1">
          <Text class="min-w-0 flex-1 truncate font-mono text-note text-faint">{there()}</Text>
          <IconButton size="sm" icon="folder" label={t("Show its file")} onPress={() => reveal(props.studio, there())} />
        </View>
      )}
    </If>
  );
}

/** The same in a list to choose from: what it plays is chosen by no more than its name. Nothing for what has no file yet. */
export function Hearable(props: { studio: Studio; item: Item }): JSX.Element {
  return (
    <If when={fileOf(props.studio, props.item) !== null}>
      <Listen studio={props.studio} item={props.item} />
    </If>
  );
}
