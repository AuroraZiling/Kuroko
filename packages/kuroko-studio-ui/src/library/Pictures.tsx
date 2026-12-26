import { type JSX, Scroll, signal, Text, Video, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Studio } from "../studio";
import { Button, type Commands, ContextMenu, Icon, IconButton, RING, Row, Tooltip } from "../ui";
import { phrases } from "../wording";
import { t, tn } from "../words";
import { commandsFor } from "./commands";
import { bring, FileDrop, Shelf } from "./Files";
import { type FileKind, FILES, type Item, lookOf, PICTURES, PROGRAMS, spaced } from "./items";
import { type How, howOf, Lift, Picture } from "./Lift";
import { Destination, Peek, Puttable } from "./Putting";
import { type Entry, formatOf, type Habits, idOf, type Listing, usesOf } from "./shown";

/** The kinds of pictures there are in every game, and those of what a game writes itself once it has any. */
export const pictureKinds = (studio: Studio): readonly FileKind[] => [
  ...PICTURES,
  ...PROGRAMS.filter((kind) => studio.snapshot().assets.some((asset) => asset.kind === kind)),
];

const GRIDS: { [size in Habits["size"]]: string } = {
  small: "grid grid-cols-3 gap-1.5 @min-[480px]:grid-cols-4 @min-[680px]:grid-cols-6 @min-[900px]:grid-cols-7 @min-[1120px]:grid-cols-9",
  medium: "grid grid-cols-2 gap-1.5 @min-[480px]:grid-cols-3 @min-[680px]:grid-cols-4 @min-[900px]:grid-cols-5 @min-[1120px]:grid-cols-6",
  large: "grid grid-cols-1 gap-2 @min-[480px]:grid-cols-2 @min-[900px]:grid-cols-3 @min-[1120px]:grid-cols-4",
};


/** Everything the script shows. One that is pressed is looked at closely beside them. */
export function Pictures(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const list = studio.library.list("pictures");
  const kinds = () => pictureKinds(studio);
  const picked = () => list.picked(kinds());
  /** The one that is looked at beside them: with several there is none that is meant. */
  const looked = () => (picked().length === 1 ? picked()[0]! : null);
  const is = (entry: Entry) => list.chosen().includes(idOf(entry));
  const press = (entry: Entry, how: How) => list.choose(entry, kinds(), how);
  const more = () => list.movements().length > 0;
  return (
    <View class="flex-1 flex-row">
      <Shelf studio={studio} title={t("Pictures")} list={list} pictured kinds={kinds()} more={more} after={() => <Movements studio={studio} list={list} />}>
        {(entries, kind) => (
          <If
            when={(PROGRAMS as readonly string[]).includes(kind) || studio.library.habits().view === "list"}
            else={
              <View class={GRIDS[studio.library.habits().size]}>
                <Each of={entries()} key={({ key }) => key}>
                  {(entry) => (
                    <Tile studio={studio} entry={entry()} marked={is(entry())} among={() => entries()} onPress={(how) => press(entry(), how)} />
                  )}
                </Each>
              </View>
            }
          >
            <Written studio={studio} entries={entries()} pictured={!(PROGRAMS as readonly string[]).includes(kind)} chosen={is} onPress={press} />
          </If>
        )}
      </Shelf>
      <If when={looked()}>
        {(entry) => (
          <Closely studio={studio} entry={entry()} among={() => list.entries(entry().kind)} onClose={() => list.chosen.set([])} />
        )}
      </If>
    </View>
  );
}

/** One picture as large as there is room, where it is, and what can be done with it. */
function Closely(props: { studio: Studio; entry: Entry; among: () => readonly Entry[]; onClose: () => void }): JSX.Element {
  const { studio } = props;
  // It stays while another one is looked at, which may be of another kind.
  const item = (): Item => ({ kind: props.entry.kind, key: props.entry.key });
  const missing = () => props.entry.missing;
  return (
    <View testID="closely" class="w-80 border-l border-border bg-background" role="group" accessibilityLabel={spaced(props.entry.key)}>
      <View class="h-12 flex-row items-center gap-1 pr-2 pl-4">
        <Text role="header" class="min-w-0 flex-1 truncate text-body font-semibold text-foreground">{spaced(props.entry.key)}</Text>
        <IconButton icon="expand" size="sm" label={t("Preview")} keys="space" onPress={() => studio.viewer.show(item(), props.among)} />
        <IconButton icon="close" size="sm" label={t("Close")} onPress={props.onClose} />
      </View>
      <Scroll class="flex-1">
        <View class="gap-4 px-4 pb-6">
          <FileDrop
            class="overflow-hidden rounded-(--radius-card)"
            over="outline-3 outline-accent"
            onFiles={([file]) => file && void studio.replaceAsset(props.entry.kind, props.entry.key, file)}
          >
            <Lift studio={studio} item={item()}>
              <Face studio={studio} entry={props.entry} whole film class="rounded-(--radius-card)" />
            </Lift>
          </FileDrop>
          <View class="gap-0.5">
            <Text class="text-note text-muted-foreground">{t(FILES[props.entry.kind].title)}</Text>
            <Text class="font-mono text-note text-faint">{props.entry.file ?? missing()?.expected[0] ?? ""}</Text>
            <If when={usesOf(props.entry) > 0} else={<Text class="text-note text-faint">{t("Used nowhere")}</Text>}>
              <Base
                onPress={() => studio.library.asked.set({ what: "uses", entries: [props.entry] })}
                class={`self-start rounded-(--radius-control) ${RING}`}
              >
                <Text class="text-note text-muted-foreground underline hover:text-foreground">
                  {tn(usesOf(props.entry), "Used at 1 place", "Used at %{count} places")}
                </Text>
              </Base>
            </If>
          </View>
          <Destination studio={studio} item={item()} />
          <View class="items-start gap-1.5">
            <Button size="sm" icon="export" onPress={() => void bring(studio, props.entry.kind, props.entry.key)}>
              {missing() ? t("Import its file…") : t("Put another file in its place…")}
            </Button>
            <If when={missing()?.file}>
              {(file) => (
                <Button size="sm" variant="ghost" icon="scene" onPress={() => studio.go(file(), { line: missing()!.line, column: 0 })}>
                  {t("Show where it is used")}
                </Button>
              )}
            </If>
          </View>
        </View>
      </Scroll>
    </View>
  );
}

export interface WrittenProps {
  studio: Studio;
  entries: Entry[];
  /** They are pictures, each of which is on its line. */
  pictured?: boolean;
  chosen?: (entry: Entry) => boolean;
  /** What a press does. Without it, it shows where one would go in. */
  onPress?: (entry: Entry, how: How) => void;
}

/** What a game brings that is written and not drawn: effects, weather, transitions. */
export function Written(props: WrittenProps): JSX.Element {
  return (
    <View class="gap-0.5 px-1 pb-1">
      <Each of={props.entries} key={({ key }) => key}>
        {(entry) => (
          <Line
            studio={props.studio}
            item={{ kind: entry().kind, key: entry().key }}
            entry={props.pictured ? entry() : undefined}
            commands={commandsFor(props.studio, entry(), () => props.entries)}
            selected={props.chosen?.(entry())}
            onPreview={() => props.studio.viewer.show({ kind: entry().kind, key: entry().key }, () => props.entries)}
            onPress={props.onPress && ((how) => props.onPress!(entry(), how))}
          />
        )}
      </Each>
    </View>
  );
}

/** How people, props and the camera move by themselves: pressed, one is opened below the stage. */
function Movements(props: { studio: Studio; list: Listing }): JSX.Element {
  const { studio, list } = props;
  const names = () => list.movements();
  const show = (key: string) => studio.viewer.show({ kind: "animation", key }, () => names().map((name) => ({ kind: "animation", key: name })));
  const commands = (key: string): Commands => [
    { label: t("Preview"), icon: "eye", keys: "space", run: () => show(key) },
    { label: t("Insert at this line"), icon: "plus", keys: "enter", run: () => studio.hand.put({ kind: "animation", key }) },
    { label: t("Change it…"), icon: "move", run: () => studio.motion.open(key) },
    null,
    { label: t("Remove it"), icon: "trash", run: () => studio.remove(`animations/${key}.yaml`, `“${spaced(key)}”`) },
  ];
  return (
    <If when={names().length > 0 || !list.narrowed()}>
      <View class="rounded-(--radius-card) border border-transparent">
        <View class="h-8 flex-row items-center gap-2 pr-0.5 pl-2">
          <Text role="header" class="text-note font-semibold text-muted-foreground">{t("Movements")}</Text>
          <Text class="flex-1 text-note text-faint tabular-nums">{names().length || ""}</Text>
          <IconButton size="sm" icon="plus" label={t("New movement")} onPress={() => studio.making.set("movement")} />
        </View>
        <View class="gap-0.5 px-1 pb-1">
          <Each of={names()} key={(name) => name}>
            {(name) => (
              <Line
                studio={studio}
                item={{ kind: "animation", key: name() }}
                commands={commands(name())}
                onPreview={() => show(name())}
                onPress={() => studio.motion.open(name())}
              />
            )}
          </Each>
        </View>
      </View>
    </If>
  );
}

export interface LineProps {
  studio: Studio;
  item: Item;
  /** With it there is its picture on the line, and what is known of its file. */
  entry?: Entry;
  commands: Commands;
  selected?: boolean;
  onPreview?: () => void;
  onPress?: (how: How) => void;
}

/** Something on a line of its own: what has no picture, or a picture in a list. */
export function Line(props: LineProps): JSX.Element {
  const { studio } = props;
  const look = () => lookOf(studio, props.item);
  const open = () => props.selected || (props.item.kind === "animation" && studio.motion.opened()?.name === props.item.key);
  const facts = (entry: Entry) =>
    phrases([usesOf(entry) === 0 ? t("Used nowhere") : tn(usesOf(entry), "Used at 1 place", "Used at %{count} places"), entry.missing !== null ? t("still to be made") : formatOf(entry).toUpperCase()]);
  return (
    <Puttable studio={studio} item={props.item} buttonClass={props.entry ? "top-2.5 right-1.5" : "top-1 right-1"}>
      <ContextMenu commands={props.commands}>
        <Lift enters={props.onPress !== undefined} studio={studio} item={props.item} onPreview={props.onPreview}>
          <If
            when={props.onPress}
            else={
              <Peek
                studio={studio}
                onPreview={props.onPreview}
                item={props.item}
                title={look().name}
                detail={props.item.kind in FILES ? t(FILES[props.item.kind as FileKind].title) : ""}
                label={look().name}
                class="h-9 flex-row items-center gap-2.5 rounded-(--radius-control) px-2.5 transition-colors duration-120 hover:bg-hover active:bg-press"
              >
                <Icon name={look().icon} size="sm" class="tint-faint" />
                <Text class="min-w-0 flex-1 truncate text-body text-foreground">{look().name}</Text>
              </Peek>
            }
          >
            {(press) => (
              <If when={props.entry} else={<Row title={look().name} icon={look().icon} selected={open()} onPress={() => press()("alone")} />}>
                {(entry) => (
                  <View
                    role="button"
                    accessibilityLabel={phrases([look().name, facts(entry())])}
                    accessibilityState={{ selected: open() }}
                    onPress={(event) => (event.clickCount === 2 ? props.onPreview?.() : press()(howOf(event)))}
                    class={`h-12 flex-row items-center gap-3 rounded-(--radius-control) px-1.5 transition-colors duration-120 active:bg-press ${open() ? "bg-chosen" : "hover:bg-hover"} ${RING}`}
                  >
                    <Face studio={studio} entry={entry()} whole={entry().kind === "prop"} class="h-9 w-16 rounded-(--radius-control)" />
                    <Text class={`min-w-0 flex-1 truncate text-body ${entry().missing ? "text-muted-foreground" : "text-foreground"}`}>{look().name}</Text>
                    <Text class="shrink truncate pr-16 text-note text-faint">{facts(entry())}</Text>
                  </View>
                )}
              </If>
            )}
          </If>
        </Lift>
      </ContextMenu>
    </Puttable>
  );
}

export interface TileProps {
  studio: Studio;
  entry: Entry;
  /** It is the one that is looked at, or that is on the stage. */
  marked: boolean;
  /** What the mark says to who cannot see it. */
  mark?: string;
  /** Those around it, to look through. */
  among?: () => readonly Entry[];
  /** What a press does. Without it, it shows the picture large, beside the list. */
  onPress?: (how: How) => void;
  /** For that: how much of the list is right of it. */
  beyond?: number;
}

/** One picture among others, to be pressed, dragged, or replaced by a file that is dropped on it. */
export function Tile(props: TileProps): JSX.Element {
  const { studio } = props;
  const item = (): Item => ({ kind: props.entry.kind, key: props.entry.key });
  const missing = () => props.entry.missing !== null;
  const over = signal(false);
  const among = () => props.among?.() ?? [props.entry];
  const preview = () => studio.viewer.show(item(), among);
  const label = () => phrases([spaced(props.entry.key), missing() && t("still to be made"), props.marked && props.mark]);
  const LOOK = "gap-1 rounded-(--radius-card) p-1 transition-colors duration-120 hover:bg-hover active:bg-press";
  const inside = () => (
    <>
      <Face
        studio={studio}
        entry={props.entry}
        whole={props.entry.kind === "prop"}
        film={over()}
        class={`rounded-(--radius-control) ${props.marked ? (missing() ? "border-accent" : "outline-2 outline-offset-1 outline-accent") : ""}`}
      />
      <Text class={`truncate px-0.5 text-note ${props.marked ? "font-semibold text-foreground" : missing() ? "text-faint" : "text-muted-foreground"}`}>
        {spaced(props.entry.key)}
      </Text>
      <If when={missing()}>
        <Tooltip label={t("Still to be made. Drop its file here")} placement="right" />
      </If>
    </>
  );
  return (
    <FileDrop
      class="min-w-0 rounded-(--radius-card)"
      over="bg-chosen"
      onFiles={([file]) => file && void studio.replaceAsset(props.entry.kind, props.entry.key, file)}
    >
      <Puttable studio={studio} item={item()} buttonClass="top-2 right-2">
        <ContextMenu commands={commandsFor(studio, props.entry, among)}>
          <Lift enters={props.onPress !== undefined} studio={studio} item={item()} onPreview={preview}>
            <If
              when={props.onPress}
              else={
                <Peek
                  studio={studio}
                  onPreview={preview}
                  item={item()}
                  title={spaced(props.entry.key)}
                  detail={props.entry.missing?.description ?? t(FILES[props.entry.kind].title)}
                  beyond={props.beyond}
                  label={label()}
                  hint={t("Shows it beside the list. Space shows it large, Enter puts it in at this line")}
                  class={LOOK}
                  picture={<Face studio={studio} entry={props.entry} whole={props.entry.kind === "prop"} film class="rounded-(--radius-control)" />}
                >
                  {inside()}
                </Peek>
              }
            >
              {(press) => (
                <View
                  role="button"
                  accessibilityLabel={label()}
                  accessibilityHint={t("Shows it beside the list. Space shows it large, Enter puts it in at this line")}
                  accessibilityState={{ selected: props.marked }}
                  onMouseEnter={() => over.set(true)}
                  onMouseLeave={() => over.set(false)}
                  onPress={(event) => (event.clickCount === 2 ? preview() : press()(howOf(event)))}
                  class={`${LOOK} ${RING}`}
                >
                  {inside()}
                </View>
              )}
            </If>
          </Lift>
        </ContextMenu>
      </Puttable>
    </FileDrop>
  );
}

interface FaceProps {
  studio: Studio;
  entry: Entry;
  whole?: boolean;
  /** A video shows its first picture. That takes a decoder, so that only the one that is looked at does. */
  film?: boolean;
  class: string;
}

/** The picture itself, or what is to be on it once it is made. */
function Face(props: FaceProps): JSX.Element {
  const icon = () => FILES[props.entry.kind].icon;
  return (
    <If
      when={props.entry.missing}
      else={
        <If
          when={props.film && props.entry.kind === "video" ? props.entry.file : null}
          else={
            <Picture
              layers={lookOf(props.studio, { kind: props.entry.kind, key: props.entry.key }).layers}
              icon={icon()}
              whole={props.whole}
              class={`aspect-video w-full ${props.class}`}
            />
          }
        >
          {(file) => (
            <View class={`aspect-video w-full overflow-hidden bg-stage ${props.class}`}>
              <Video src={props.studio.url(file())} paused muted class="absolute inset-0" style={{ objectFit: "contain" }} />
            </View>
          )}
        </If>
      }
    >
      {(asset) => (
        <View class={`aspect-video w-full items-center justify-center border border-dashed border-input px-1.5 ${props.class}`}>
          <If when={asset().description} else={<Icon name={icon()} class="tint-faint" />}>
            {(words) => <Text class="line-clamp-3 text-center text-note text-muted-foreground">{words()}</Text>}
          </If>
        </View>
      )}
    </If>
  );
}
