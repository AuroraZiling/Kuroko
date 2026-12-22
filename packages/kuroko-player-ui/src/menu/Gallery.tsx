import { Image, keymap, Scroll, signal, Text, View } from "nsh";
import { Button, Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { Gallery as GalleryInfo } from "../runtime/protocol";
import { BackdropPlaceholder } from "../stage/Placeholder";
import { FrameContext, Icon, PRESSABLE, Tabs } from "../ui";

type Picture = GalleryInfo["images"][number];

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

/** One picture over the whole window. */
function Viewer(props: { player: Player; pictures: readonly Picture[]; shown: number | null; onShow: (index: number | null) => void }) {
  const step = (by: number) => {
    if (props.shown !== null) props.onShow((props.shown + by + props.pictures.length) % props.pictures.length);
  };
  const height = signal(0);
  keymap.bind({ left: () => step(-1), right: () => step(1) }, { scope: "window", when: "notEditing" });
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
        onPress={() => props.onShow(null)}
        onLayout={({ bounds }) => height.set(bounds.size.height)}
      >
        <Each of={props.shown === null ? [] : [props.pictures[props.shown]!]} key={(picture) => picture.key}>
          {(picture) => (
            <View class="absolute inset-0">
              <PictureView player={props.player} picture={picture()} height={height()} />
            </View>
          )}
        </Each>
      </Button>
    </Dialog>
  );
}

/** The pictures seen and the endings reached. */
export function Gallery(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const { images, endings } = player.gallery();
  const unlocked = images.filter((image) => image.unlocked);
  const tab = signal<"images" | "endings">(images.length > 0 ? "images" : "endings");
  const shown = signal<number | null>(null);
  const width = signal(0);
  const columns = () => (frame().compact ? 2 : 4);
  const cell = () => Math.floor((width() - 16 * (columns() - 1)) / columns());
  const count = () =>
    tab() === "images"
      ? t("gallery.count", { seen: unlocked.length, all: images.length })
      : t("gallery.count", { seen: endings.filter((ending) => ending.reached).length, all: endings.length });

  const pictures = () => (
    <View class="flex-row flex-wrap gap-4" onLayout={({ bounds }) => width.set(bounds.size.width)}>
      <Each of={width() > 0 ? images : []} key="index">
        {(image, index) => (
          <Button
            disabled={!image().unlocked}
            accessibilityLabel={image().unlocked ? (image().description ?? image().key) : t("gallery.locked", { number: index() + 1 })}
            onPress={() => shown.set(unlocked.indexOf(image()))}
            class={`overflow-hidden rounded-(--radius) border border-border bg-muted hover:border-primary ${PRESSABLE}`}
            style={{ width: cell(), height: (cell() * 9) / 16 }}
          >
            <If
              when={image().unlocked}
              else={
                <View class="flex-1 items-center justify-center">
                  <Icon name="lock" class="tint-muted-foreground" />
                </View>
              }
            >
              <PictureView player={player} picture={image()} height={(cell() * 9) / 16} />
            </If>
          </Button>
        )}
      </Each>
    </View>
  );
  const ends = () => (
    <View class="gap-2">
      <Each of={endings} key="index">
        {(ending) => (
          <View class="h-14 flex-row items-center gap-4 rounded-(--radius) border border-border bg-card px-5">
            <Icon name={ending().reached ? "gallery" : "lock"} class={ending().reached ? "tint-primary" : "tint-muted-foreground"} />
            <Text class={`text-base ${ending().reached ? "font-medium text-card-foreground" : "text-muted-foreground"}`}>
              {ending().reached ? (ending().title ?? t("gallery.unnamed")) : t("gallery.unreached")}
            </Text>
          </View>
        )}
      </Each>
    </View>
  );
  return (
    <View class="flex-1 gap-4">
      <View class="flex-row items-center gap-4">
        <If when={images.length > 0 && endings.length > 0}>
          <Tabs
            label={t("page.gallery")}
            variant="row"
            items={[
              { value: "images", label: t("gallery.pictures") },
              { value: "endings", label: t("gallery.endings") },
            ]}
            value={tab()}
            onChange={tab.set}
          />
        </If>
        <Text class="text-sm text-muted-foreground tabular-nums">{count()}</Text>
      </View>
      <Scroll class="flex-1" contentClass="pb-6">
        <If when={tab() === "images"} else={ends}>{pictures}</If>
      </Scroll>
      <Viewer player={player} pictures={unlocked} shown={shown()} onShow={shown.set} />
    </View>
  );
}
