import { type JSX, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";
import { type Player, TitlePicture } from "kuroko-player-ui";

import { pickAsset, split } from "../files";
import { bring, FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import { Picture } from "../library/Lift";
import type { AssetKind } from "../native/types";
import type { Rehearsal } from "../stage/rehearsal";
import { Dark } from "../stage/Stage";
import type { Studio } from "../studio";
import { storyFont } from "../theme";
import { Button, Field, RING, Section, Sheet, TextInput, Tooltip } from "../ui";
import { t } from "../words";

/** What the files of the title screen are called, whatever their kind. */
const TITLE = "title";
/** How high the words below the picture are. */
const WORDS = 56;

const ownOf = (studio: Studio, kind: AssetKind): string | null =>
  studio.snapshot().assets.find((asset) => asset.kind === kind && asset.key === TITLE)?.file ?? null;
const taken = (studio: Studio, from: string | undefined) => from !== undefined && studio.importAsset("bg", TITLE, from);

/** The first thing a player sees, as large as there is room for it. A picture can be dropped on it. */
export function TitlePreview(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const room = signal({ width: 0, height: 0 });
  return (
    <View class="flex-1 p-4">
      <View class="flex-1 gap-3" onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}>
        <FileDrop
          class="aspect-video w-full overflow-hidden rounded-(--radius-card) outline-offset-2"
          over="outline-3 outline-accent"
          maxWidth={Math.max(200, (room().height - WORDS) * (16 / 9))}
          onFiles={([file]) => taken(studio, file)}
        >
          <If when={rehearsal.player()} else={<Dark studio={studio} />}>{(player) => <Screen player={player()} />}</If>
        </FileDrop>
        <Text class="text-note text-pretty text-muted-foreground">
          {studio.snapshot().ui_parts.title
            ? t("The game draws its own with %{title}. This is the player's.", { title: studio.snapshot().ui_parts.title! })
            : ownOf(studio, "bg") === null
              ? t("What a player sees first. It has no picture yet: drop one on it, or choose one.")
              : t("What a player sees first. Drop another picture on it to change it.")}
        </Text>
      </View>
    </View>
  );
}

/** What the title screen is made of: the game's title, its picture, its music, and the icon of the game. */
export function TitleScreen(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const assets = () => studio.snapshot().assets;
  const own = (kind: AssetKind) => ownOf(studio, kind);
  const others = () => assets().filter(({ kind, key }) => (kind === "bg" && key !== TITLE) || kind === "cg");
  const take = (from: string) => taken(studio, from);
  const icon = () => {
    const file = studio.snapshot().manifest.icon;
    return file !== undefined && assets().some((asset) => asset.file === file) ? [{ url: studio.url(file) }] : [];
  };
  const takeIcon = (from: string) => {
    const file = studio.importAsset("ui", "icon", from);
    if (file !== null) studio.setManifest(["icon"], file);
  };
  const bringIcon = async () => {
    const file = await pickAsset("ui");
    if (file !== null) takeIcon(file);
  };
  return (
    <Sheet>
      <Section title={t("Picture")} hint={t("It fills the window, behind the title and the menu.")}>
        <View class="flex-row items-center gap-2">
          <Button icon="image" onPress={() => void bring(studio, "bg", TITLE)}>
            {own("bg") === null ? t("Choose a picture…") : t("Choose another…")}
          </Button>
          <If when={own("bg") !== null}>
            <Button variant="ghost" onPress={() => studio.removeAsset("bg", TITLE, t("The title picture"))}>{t("Take it away")}</Button>
          </If>
        </View>
        <If when={others().length > 0}>
          <View class="gap-1.5">
            <Text class="text-note text-faint">{t("Or a copy of one that is in the game")}</Text>
            <View class="flex-row flex-wrap gap-1.5">
              <Each of={others()} key={({ file }) => file}>
                {(asset) => (
                  <Base
                    accessibilityLabel={t("%{key} as the title picture", { key: spaced(asset().key) })}
                    onPress={() => take(`${studio.snapshot().folder}/${asset().file}`)}
                    class={`rounded-(--radius-control) p-0.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
                  >
                    <Picture layers={[{ url: studio.url(asset().file) }]} icon="image" class="h-15 w-27 rounded-(--radius-control)" />
                    <Tooltip label={spaced(asset().key)} />
                  </Base>
                )}
              </Each>
            </View>
          </View>
        </If>
      </Section>
      <Section title={t("Title and music")}>
        <View class="gap-2.5">
          <Field layout="row" label={t("Title")}>
            <TextInput
              label={t("Title")}
              value={studio.snapshot().manifest.title}
              onChange={(title) => title.trim() !== "" && studio.setManifest(["title"], title.trim())}
            />
          </Field>
          <Field layout="row" label={t("Music")} hint={own("bgm") === null ? t("Without any, the title screen is silent.") : undefined}>
            <View class="flex-row items-center gap-2">
              <Button icon="music" onPress={() => void bring(studio, "bgm", TITLE)}>
                {own("bgm") === null ? t("Choose music…") : t("Choose another…")}
              </Button>
              <If when={own("bgm")}>
                {(file) => (
                  <>
                    <Text class="truncate shrink text-note text-muted-foreground">{split(file()).name}</Text>
                    <Button variant="ghost" onPress={() => studio.removeAsset("bgm", TITLE, t("The title music"))}>{t("Take it away")}</Button>
                  </>
                )}
              </If>
            </View>
          </Field>
        </View>
      </Section>
      <Section title={t("Icon")} hint={t("The picture of the exported game: its program, its window, the tab of its page. A square one of 512 pixels or more is best.")}>
        <FileDrop
          class="-ml-2 flex-row items-center gap-4 self-start rounded-(--radius-card) border border-dashed p-2 pr-4"
          over="border-accent bg-chosen"
          idle="border-transparent"
          onFiles={([file]) => file !== undefined && takeIcon(file)}
        >
          <Picture whole layers={icon()} icon="image" class="size-18 rounded-(--radius-card)" />
          <View class="flex-row items-center gap-2">
            <Button icon="image" onPress={() => void bringIcon()}>{icon().length === 0 ? t("Choose an icon…") : t("Choose another icon…")}</Button>
            <If when={studio.snapshot().manifest.icon !== undefined}>
              <Button variant="ghost" onPress={() => studio.setManifest(["icon"], null)}>{t("Use Kuroko's")}</Button>
            </If>
          </View>
        </FileDrop>
      </Section>
    </Sheet>
  );
}

function Screen(props: { player: Player }): JSX.Element {
  const room = signal({ width: 0, height: 0 });
  return (
    <View
      role="image"
      accessibilityLabel={t("Title screen: %{title}", { title: props.player.game().title })}
      class={`flex-1 bg-stage ${storyFont(props.player.game().theme)}`}
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0}>
        <TitlePicture player={props.player} width={room().width} height={room().height} />
      </If>
    </View>
  );
}
