import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { ContextMenu, Icon, RING, Tooltip } from "../ui";
import { commandsFor, type Entry, FileDrop, Shelf } from "./Files";
import { FILES, type Item, lookOf, type PictureKind, spaced } from "./items";
import { Lift, Picture } from "./Lift";

const KINDS: readonly PictureKind[] = ["bg", "cg", "prop", "mask", "video"];

/** Everything the script shows. */
export function Pictures(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <Shelf studio={studio} title="Pictures" hint="Drag one to the script or the stage." kinds={KINDS}>
      {(entries) => (
        <View class="@container">
          <View class="grid grid-cols-2 gap-1 @min-[330px]:grid-cols-3">
            <Each of={entries()} key={({ key }) => key}>
              {(entry) => <Tile studio={studio} entry={entry()} />}
            </Each>
          </View>
        </View>
      )}
    </Shelf>
  );
}

function Tile(props: { studio: Studio; entry: Entry }): JSX.Element {
  const { studio } = props;
  const { hand } = studio;
  const item = (): Item => ({ kind: props.entry.kind, key: props.entry.key });
  const missing = () => props.entry.missing;
  const now = () => hand.scenery()?.kind === props.entry.kind && hand.scenery()?.key === props.entry.key;
  const label = () => [spaced(props.entry.key), missing() && "still to be made", now() && "on the stage"].filter(Boolean).join(", ");
  return (
    <FileDrop
      class="min-w-0 rounded-(--radius-card)"
      over="bg-chosen"
      onFiles={(files) => files[0] && studio.importAsset(props.entry.kind, props.entry.key, files[0])}
    >
      <ContextMenu commands={commandsFor(studio, props.entry)}>
        <Lift studio={studio} item={item()}>
          <Base
            accessibilityLabel={label()}
            accessibilityHint="Puts it in at this line"
            onPress={() => hand.put(item())}
            class={`gap-1 rounded-(--radius-card) p-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
          >
            <If
              when={missing()}
              else={
                <Picture
                  layers={lookOf(studio, item()).layers}
                  icon={FILES[props.entry.kind].icon}
                  whole={props.entry.kind === "prop"}
                  class={`aspect-video w-full rounded-(--radius-control) ${now() ? "outline-2 outline-offset-1 outline-accent" : ""}`}
                />
              }
            >
              {(asset) => (
                <View
                  class={`aspect-video w-full items-center justify-center rounded-(--radius-control) border border-dashed px-1.5 ${now() ? "border-accent" : "border-input"}`}
                >
                  <If when={asset().description} else={<Icon name={FILES[props.entry.kind].icon} class="tint-faint" />}>
                    {(words) => <Text class="line-clamp-3 text-center text-note text-muted-foreground">{words()}</Text>}
                  </If>
                </View>
              )}
            </If>
            <Text class={`truncate px-0.5 text-note ${now() ? "font-semibold text-foreground" : missing() ? "text-faint" : "text-muted-foreground"}`}>
              {spaced(props.entry.key)}
            </Text>
            <If when={missing()}>
              <Tooltip label="Still to be made. Drop its file here" placement="right" />
            </If>
          </Base>
        </Lift>
      </ContextMenu>
    </FileDrop>
  );
}
