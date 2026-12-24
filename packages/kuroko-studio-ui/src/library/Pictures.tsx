import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { type Commands, ContextMenu, Icon, IconButton, RING, Row, Tooltip } from "../ui";
import { t } from "../words";
import { commandsFor, type Entry, FileDrop, Shelf } from "./Files";
import { FILES, type Item, lookOf, type PictureKind, type ProgramKind, spaced } from "./items";
import { Lift, Picture } from "./Lift";

const KINDS: readonly PictureKind[] = ["bg", "cg", "prop", "mask", "video"];
const PROGRAMS: readonly ProgramKind[] = ["particle", "effect", "transition"];

/** Everything the script shows. */
export function Pictures(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  // Few games write any: they have no place here until there is one.
  const kinds = () => [...KINDS, ...PROGRAMS.filter((kind) => studio.snapshot().assets.some((asset) => asset.kind === kind))];
  return (
    <Shelf
      studio={studio}
      title={t("Pictures")}
      hint={t("Drag one to the script or the stage.")}
      kinds={kinds()}
      after={(query) => <Movements studio={studio} query={query()} />}
    >
      {(entries, kind) => (
        <If
          when={(PROGRAMS as readonly string[]).includes(kind)}
          else={
            <View class="@container">
              <View class="grid grid-cols-2 gap-1 @min-[330px]:grid-cols-3">
                <Each of={entries()} key={({ key }) => key}>
                  {(entry) => <Tile studio={studio} entry={entry()} />}
                </Each>
              </View>
            </View>
          }
        >
          <View class="gap-0.5 px-1 pb-1">
            <Each of={entries()} key={({ key }) => key}>
              {(entry) => (
                <Line
                  studio={studio}
                  item={{ kind: entry().kind, key: entry().key }}
                  commands={commandsFor(studio, entry())}
                  onPress={() => studio.hand.put({ kind: entry().kind, key: entry().key })}
                />
              )}
            </Each>
          </View>
        </If>
      )}
    </Shelf>
  );
}

/** How people, props and the camera move by themselves: pressed, one is opened below the stage. */
function Movements(props: { studio: Studio; query: string }): JSX.Element {
  const { studio } = props;
  const words = () => props.query.trim().toLowerCase();
  const names = () => Object.keys(studio.snapshot().animations).filter((name) => `${name} ${spaced(name)}`.toLowerCase().includes(words()));
  const commands = (key: string): Commands => [
    { label: t("Put in at this line"), icon: "enter", run: () => studio.hand.put({ kind: "animation", key }) },
    { label: t("Change it…"), icon: "move", run: () => studio.motion.open(key) },
    null,
    { label: t("Remove it"), icon: "trash", run: () => studio.remove(`animations/${key}.yaml`, `“${spaced(key)}”`) },
  ];
  return (
    <If when={names().length > 0 || words() === ""}>
      <View class="rounded-(--radius-card) border border-transparent">
        <View class="h-8 flex-row items-center gap-2 pr-0.5 pl-2">
          <Text role="header" class="text-note font-semibold text-muted-foreground">{t("Movements")}</Text>
          <Text class="flex-1 text-note text-faint tabular-nums">{names().length || ""}</Text>
          <IconButton size="sm" icon="plus" label={t("New movement")} onPress={() => studio.making.set("movement")} />
        </View>
        <View class="gap-0.5 px-1 pb-1">
          <Each of={names()} key={(name) => name}>
            {(name) => (
              <Line studio={studio} item={{ kind: "animation", key: name() }} commands={commands(name())} onPress={() => studio.motion.open(name())} />
            )}
          </Each>
        </View>
      </View>
    </If>
  );
}

/** Something without a picture. */
function Line(props: { studio: Studio; item: Item; commands: Commands; onPress: () => void }): JSX.Element {
  const look = () => lookOf(props.studio, props.item);
  const open = () => props.item.kind === "animation" && props.studio.motion.opened()?.name === props.item.key;
  return (
    <ContextMenu commands={props.commands}>
      <Lift studio={props.studio} item={props.item}>
        <Row title={look().name} icon={look().icon} selected={open()} onPress={props.onPress} />
      </Lift>
    </ContextMenu>
  );
}

function Tile(props: { studio: Studio; entry: Entry }): JSX.Element {
  const { studio } = props;
  const { hand } = studio;
  const item = (): Item => ({ kind: props.entry.kind, key: props.entry.key });
  const missing = () => props.entry.missing;
  const now = () => hand.scenery()?.kind === props.entry.kind && hand.scenery()?.key === props.entry.key;
  const label = () => [spaced(props.entry.key), missing() && t("still to be made"), now() && t("on the stage")].filter(Boolean).join(", ");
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
            accessibilityHint={t("Puts it in at this line")}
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
              <Tooltip label={t("Still to be made. Drop its file here")} placement="right" />
            </If>
          </Base>
        </Lift>
      </ContextMenu>
    </FileDrop>
  );
}
