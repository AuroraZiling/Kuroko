import { Image, keymap, Scroll, signal, Text, View } from "nsh";
import { Button, Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { Gallery as GalleryInfo, Piece } from "../runtime/protocol";
import { BackdropPlaceholder } from "../stage/Placeholder";
import { FrameContext, Icon, IconButton, PRESSABLE, Tabs, useInsets, useSounds } from "../ui";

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
  const insets = useInsets();
  keymap.bind({ left: () => step(-1), right: () => step(1) }, { when: "notEditing" });
  return (
    <Dialog
      open={props.shown !== null}
      animation="fade"
      accessibilityLabel={t("gallery.picture")}
      onOpenChange={({ open }) => !open && props.onShow(null)}
      class="flex-1 bg-stage"
    >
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
    </Dialog>
  );
}

/** A group in the list: its first picture the player saw, and how many of them. */
function Thumbnail(props: { player: Player; group: Group; number: number; width: number; onOpen: () => void }) {
  const { group } = props;
  const height = () => (props.width * 9) / 16;
  const first = group.seen[0];
  const { moved, pressed } = useSounds(() => first !== undefined);
  const count = t("gallery.count", { seen: group.seen.length, all: group.images.length });
  const name = first === undefined ? t("gallery.locked", { number: props.number }) : (group.title ?? first.description ?? first.key);
  return (
    <Button
      {...moved}
      disabled={first === undefined}
      accessibilityLabel={first !== undefined && group.images.length > 1 ? `${name}, ${count}` : name}
      onPress={() => {
        pressed();
        props.onOpen();
      }}
      class={`overflow-hidden rounded-(--radius) border border-border bg-muted hover:border-primary ${PRESSABLE}`}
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
        <View class="absolute bottom-2 right-2 rounded-(--radius) bg-card/85 px-2.5 py-1">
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
  const { moved, pressed } = useSounds();
  const plays = () => player.music()?.key === piece.key;
  return (
    <Button
      {...moved}
      accessibilityLabel={[piece.title, piece.composer].filter(Boolean).join(", ")}
      accessibilityState={{ pressed: plays() }}
      onPress={() => {
        pressed();
        player.playMusic(plays() ? null : piece);
      }}
      class={`${ROW} hover:border-primary ${plays() ? "border-primary" : "border-border"} ${PRESSABLE}`}
    >
      <Icon name={plays() ? "pause" : "auto"} class={plays() ? "tint-primary" : "tint-muted-foreground"} />
      <Text class={`flex-1 truncate text-base text-card-foreground ${plays() ? "font-semibold" : "font-medium"}`}>{piece.title}</Text>
      <If when={piece.composer}>{(composer) => <Text class="truncate text-sm text-muted-foreground">{composer()}</Text>}</If>
    </Button>
  );
}

type TabName = "images" | "music" | "endings";

/** The pictures seen, the music heard and the endings reached. */
export function Gallery(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const { images, groups: made, endings, music, music_count } = player.gallery();
  const groups = made.map(({ title, images: places }): Group => {
    const all = places.map((place) => images[place]!);
    return { title, images: all, seen: all.filter((image) => image.unlocked) };
  });
  const shots = groups.flatMap((group) => group.seen.map((picture): Shot => ({ picture, group })));
  const tabs: { value: TabName; label: () => string; count: () => string }[] = [];
  const counted = (seen: number, all: number) => () => t("gallery.count", { seen, all });
  if (images.length > 0) tabs.push({ value: "images", label: () => t("gallery.pictures"), count: counted(shots.length, images.length) });
  if (music_count > 0) tabs.push({ value: "music", label: () => t("gallery.music"), count: counted(music.length, music_count) });
  if (endings.length > 0) {
    tabs.push({ value: "endings", label: () => t("gallery.endings"), count: counted(endings.filter((ending) => ending.reached).length, endings.length) });
  }
  const tab = signal<TabName>(tabs[0]?.value ?? "images");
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
  const content = { images: pictures, music: pieces, endings: ends };
  return (
    <View class="flex-1 gap-4">
      <View class="flex-row items-center gap-4">
        <If when={tabs.length > 1}>
          <Tabs
            label={t("page.gallery")}
            variant="row"
            items={tabs.map(({ value, label }) => ({ value, label: label() }))}
            value={tab()}
            onChange={tab.set}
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
