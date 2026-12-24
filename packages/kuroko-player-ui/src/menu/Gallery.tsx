import { Image, keymap, Scroll, signal, Text, View } from "nsh";
import { Button, Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import { follow } from "../follow";
import { rightToLeft } from "../language";
import type { Player } from "../player";
import type { Gallery as GalleryInfo, Piece } from "../runtime/protocol";
import { BackdropPlaceholder } from "../stage/Placeholder";
import { FrameContext, Icon, IconButton, Layer, PRESSABLE, Tabs, useInsets, useControl } from "../ui";
import { Scenery } from "./Scenery";

type Picture = GalleryInfo["images"][number];

/** Pictures that belong together, such as one scene in several faces. */
interface Group {
  title: string | null;
  images: readonly Picture[];
  /** Those the player has seen. */
  seen: readonly Picture[];
}

/** A picture the viewer goes to: which one of its group it is. */
interface Shot {
  picture: Picture;
  group: Group;
}

function PictureView(props: { player: Player; picture: Picture; height: number }) {
  return (
    <If
      when={props.picture.path}
      else={<BackdropPlaceholder backdrop={{ kind: "cg", key: props.picture.key, description: props.picture.description }} height={props.height} />}
    >
      {(path) => <Image src={props.player.url(path())} accessibilityLabel={props.picture.description ?? props.picture.key} class="absolute inset-0 object-cover" />}
    </If>
  );
}

/** One picture over the whole window, with the way to the others. */
function Viewer(props: { player: Player; shots: readonly Shot[]; shown: number | null; onShow: (index: number | null) => void }) {
  const { player } = props;
  const step = (by: number) => {
    if (props.shown !== null) props.onShow((props.shown + by + props.shots.length) % props.shots.length);
  };
  const height = signal(0);
  const shot = () => (props.shown === null ? null : props.shots[props.shown]!);
  const caption = ({ picture, group }: Shot) =>
    [group.title, group.images.length > 1 ? t("gallery.count", { seen: group.images.indexOf(picture) + 1, all: group.images.length }) : null]
      .filter((part) => part !== null)
      .join(" · ");
  follow(shot, (shot) => shot !== null && player.voicing.tell([shot.picture.description ?? "", caption(shot)]));
  const insets = useInsets();
  const onward = () => (rightToLeft() ? -1 : 1);
  keymap.bind({ left: () => step(-onward()), right: () => step(onward()) }, { when: "notEditing" });
  return (
    <Dialog
      open={props.shown !== null}
      animation="fade"
      accessibilityLabel={t("gallery.picture")}
      onOpenChange={({ open }) => !open && props.onShow(null)}
      class="flex-1 bg-stage"
    >
      <Layer open={() => props.shown !== null} close={() => props.onShow(null)} turn={step}>
        <Button
          accessibilityLabel={t("gallery.close")}
          class="flex-1"
          onPress={() => {
            player.sound("close");
            props.onShow(null);
          }}
          onLayout={({ bounds }) => height.set(bounds.size.height)}
        >
          <Each of={shot() ? [shot()!.picture] : []} key={(picture) => picture.key}>
            {(picture) => (
              <View class="absolute inset-0">
                <PictureView player={player} picture={picture()} height={height()} />
              </View>
            )}
          </Each>
        </Button>
        <View class="absolute inset-x-0 bottom-0 flex-row items-center justify-center gap-3 p-6" style={{ pointerEvents: "box-none", paddingBottom: 24 + insets().bottom }}>
          <If when={props.shots.length > 1}>
            <IconButton icon="previous" label={t("gallery.previous")} variant="stage" onPress={() => step(-1)} />
          </If>
          <If when={shot() ? caption(shot()!) : ""}>
            {(words) => (
              <View class="pointer-events-none h-11 justify-center rounded-(--radius) bg-scrim px-4">
                <Text accessibilityLiveRegion="polite" class="text-base text-stage-foreground tabular-nums">
                  {words()}
                </Text>
              </View>
            )}
          </If>
          <If when={props.shots.length > 1}>
            <IconButton icon="next" label={t("gallery.next")} variant="stage" onPress={() => step(1)} />
          </If>
        </View>
      </Layer>
    </Dialog>
  );
}

/** A group in the list: its first picture the player saw, and how many of them. */
function Thumbnail(props: { player: Player; group: Group; number: number; width: number; onOpen: () => void }) {
  const { group } = props;
  const height = () => (props.width * 9) / 16;
  const first = group.seen[0];
  const count = t("gallery.count", { seen: group.seen.length, all: group.images.length });
  const name = first === undefined ? t("gallery.locked", { number: props.number }) : (group.title ?? first.description ?? first.key);
  const label = first !== undefined && group.images.length > 1 ? `${name}, ${count}` : name;
  const { moved, press, ring } = useControl(() => props.onOpen(), { label: () => label, enabled: () => first !== undefined });
  return (
    <Button
      {...moved}
      disabled={first === undefined}
      accessibilityLabel={label}
      onPress={press}
      class={`overflow-hidden rounded-(--radius) border border-border bg-muted hover:border-primary ${PRESSABLE} ${ring()}`}
      style={{ width: props.width, height: height() }}
    >
      {first === undefined ? (
        <View class="flex-1 items-center justify-center">
          <Icon name="lock" class="tint-muted-foreground" />
        </View>
      ) : (
        <PictureView player={props.player} picture={first} height={height()} />
      )}
      {group.images.length > 1 && (
        <View class="absolute bottom-2 end-2 rounded-(--radius) bg-card/85 px-2.5 py-1">
          <Text class="text-xs font-medium text-card-foreground tabular-nums">{count}</Text>
        </View>
      )}
    </Button>
  );
}

const ROW = "h-14 flex-row items-center gap-4 rounded-(--radius) border bg-card px-5";

/** A piece of the music, which plays until another one does or the gallery closes. */
function PieceRow(props: { player: Player; piece: Piece }) {
  const { player, piece } = props;
  const plays = () => player.music()?.key === piece.key;
  const label = [piece.title, piece.composer].filter(Boolean).join(", ");
  const { moved, press, ring } = useControl(() => player.playMusic(plays() ? null : piece), { label: () => label });
  return (
    <Button
      {...moved}
      accessibilityLabel={label}
      accessibilityState={{ pressed: plays() }}
      onPress={press}
      class={`${ROW} hover:border-primary ${plays() ? "border-primary" : "border-border"} ${PRESSABLE} ${ring()}`}
    >
      <Icon name={plays() ? "pause" : "auto"} class={plays() ? "tint-primary" : "tint-muted-foreground"} />
      <Text class={`flex-1 truncate text-base text-card-foreground ${plays() ? "font-semibold" : "font-medium"}`}>{piece.title}</Text>
      <If when={piece.composer}>{(composer) => <Text class="truncate text-sm text-muted-foreground">{composer()}</Text>}</If>
    </Button>
  );
}

/** A scene that can be read again once it was read to its end. */
function Scene(props: { player: Player; scene: GalleryInfo["replays"][number]; width: number; onOpen: () => void }) {
  const { scene } = props;
  const { moved, press, ring } = useControl(() => props.onOpen(), { label: () => scene.title ?? "", language: () => props.player.game().language, enabled: () => scene.open });
  return (
    <Button
      {...moved}
      disabled={!scene.open}
      accessibilityLabel={scene.open ? scene.title : t("gallery.unread")}
      onPress={press}
      class={`overflow-hidden rounded-(--radius) border border-border bg-card hover:border-primary ${PRESSABLE} ${ring()}`}
      style={{ width: props.width }}
    >
      <View style={{ height: (props.width * 9) / 16 }}>
        {scene.open ? (
          <Scenery player={props.player} picture={scene.picture} />
        ) : (
          <View class="flex-1 items-center justify-center bg-muted">
            <Icon name="lock" class="tint-muted-foreground" />
          </View>
        )}
      </View>
      <View class="h-11 justify-center px-3">
        <Text class={`text-base ${scene.open ? "font-medium text-card-foreground" : "text-muted-foreground"}`} style={{ numberOfLines: 1 }}>
          {scene.open ? scene.title : t("gallery.unread")}
        </Text>
      </View>
    </Button>
  );
}

type TabName = "images" | "replays" | "music" | "endings";

/** The pictures seen, the scenes to read again, the music heard and the endings reached. */
export function Gallery(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const { replays, images, groups: made, endings, music, music_count } = player.gallery();
  const groups = made.map(({ title, images: places }): Group => {
    const all = places.map((place) => images[place]!);
    return { title, images: all, seen: all.filter((image) => image.unlocked) };
  });
  const shots = groups.flatMap((group) => group.seen.map((picture): Shot => ({ picture, group })));
  const tabs: { value: TabName; label: () => string; count: () => string }[] = [];
  const counted = (seen: number, all: number) => () => t("gallery.count", { seen, all });
  if (images.length > 0) tabs.push({ value: "images", label: () => t("gallery.pictures"), count: counted(shots.length, images.length) });
  if (replays.length > 0) tabs.push({ value: "replays", label: () => t("gallery.replays"), count: counted(replays.filter(({ open }) => open).length, replays.length) });
  if (music_count > 0) tabs.push({ value: "music", label: () => t("gallery.music"), count: counted(music.length, music_count) });
  if (endings.length > 0) {
    tabs.push({ value: "endings", label: () => t("gallery.endings"), count: counted(endings.filter((ending) => ending.reached).length, endings.length) });
  }
  const left = tabs.find(({ value }) => value === player.tabs.get("gallery"));
  const tab = signal<TabName>((left ?? tabs[0])?.value ?? "images");
  const shown = signal<number | null>(null);
  const width = signal(0);
  const columns = () => (frame().compact ? 2 : 4);
  const cell = () => Math.floor((width() - 16 * (columns() - 1)) / columns());

  const pictures = () => (
    <View class="flex-row flex-wrap gap-4" onLayout={({ bounds }) => width.set(bounds.size.width)}>
      <Each of={width() > 0 ? groups : []} key="index">
        {(group, index) => (
          <Thumbnail
            player={player}
            group={group()}
            number={index() + 1}
            width={cell()}
            onOpen={() => {
              player.sound("open");
              shown.set(shots.findIndex((shot) => shot.group === group()));
            }}
          />
        )}
      </Each>
    </View>
  );
  const pieces = () => (
    <View class="gap-2">
      <Each of={music} key={(piece) => piece.key}>
        {(piece) => <PieceRow player={player} piece={piece()} />}
      </Each>
      <If when={music.length === 0}>
        <Text class="py-6 text-base text-muted-foreground">{t("gallery.noMusic")}</Text>
      </If>
    </View>
  );
  const ends = () => (
    <View class="gap-2">
      <Each of={endings} key="index">
        {(ending) => (
          <View class={`${ROW} border-border`}>
            <Icon name={ending().reached ? "gallery" : "lock"} class={ending().reached ? "tint-primary" : "tint-muted-foreground"} />
            <Text class={`text-base ${ending().reached ? "font-medium text-card-foreground" : "text-muted-foreground"}`}>
              {ending().reached ? (ending().title ?? t("gallery.unnamed")) : t("gallery.unreached")}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
  const scenes = () => (
    <View class="flex-row flex-wrap gap-4" onLayout={({ bounds }) => width.set(bounds.size.width)}>
      <Each of={width() > 0 ? replays : []} key="index">
        {(scene, index) => <Scene player={player} scene={scene()} width={cell()} onOpen={() => player.replay(index())} />}
      </Each>
    </View>
  );
  const content = { images: pictures, replays: scenes, music: pieces, endings: ends };
  return (
    <View class="flex-1 gap-4">
      <View class="flex-row items-center gap-4">
        <If when={tabs.length > 1}>
          <Tabs
            label={t("page.gallery")}
            variant="row"
            items={tabs.map(({ value, label }) => ({ value, label: label() }))}
            value={tab()}
            onChange={(value) => {
              player.tabs.set("gallery", value);
              tab.set(value);
            }}
          />
        </If>
        <Text class="text-sm text-muted-foreground tabular-nums">{tabs.find(({ value }) => value === tab())?.count() ?? ""}</Text>
      </View>
      <Scroll class="flex-1" contentClass="pb-6">
        <Each of={[tab()]} key={(name) => name}>
          {(name) => content[name()]()}
        </Each>
      </Scroll>
      <Viewer player={player} shots={shots} shown={shown()} onShow={shown.set} />
    </View>
  );
}
