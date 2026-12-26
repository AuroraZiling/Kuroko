import { cleanup, effect, keymap, type JSX, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";
import { follow, type Player, TitlePicture } from "kuroko-player-ui";

import { pickAsset, split, urlOf } from "../files";
import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import { Picture } from "../library/Lift";
import type { AssetKind } from "../native/types";
import type { Rehearsal } from "../stage/rehearsal";
import { Dark } from "../stage/Stage";
import type { Studio } from "../studio";
import { storyFont } from "../theme";
import { Button, Field, IconButton, RING, Section, Sheet, Tabs, TextInput, Tooltip } from "../ui";
import { t } from "../words";
import { TITLE, type TitleKind, type Trial } from "./titling";

/** How high the words below the picture are, and how high they are with what can be done with one that is tried. */
const WORDS = 56;
const TRIED = 104;

const ownOf = (studio: Studio, kind: AssetKind): string | null =>
  studio.snapshot().assets.find((asset) => asset.kind === kind && asset.key === TITLE)?.file ?? null;
const tried = (studio: Studio, from: string | undefined) => void (from !== undefined && studio.titling.try("bg", from));
const choose = async (studio: Studio, kind: TitleKind) => {
  const file = await pickAsset(kind);
  if (file !== null) studio.titling.try(kind, file);
};

/** The first thing a player sees, as large as there is room for it. A picture can be dropped on it. */
export function TitlePreview(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const { titling } = studio;
  const room = signal({ width: 0, height: 0 });
  const trying = () => titling.picture() !== null || titling.music() !== null;
  // Whoever goes away without a word wants nothing of it.
  follow(
    () => studio.view() === "look" && studio.lookPart() === "title",
    (here) => !here && titling.cancel(),
  );
  effect(() => {
    if (trying()) cleanup(keymap.bind({ escape: () => titling.cancel() }, { scope: "window" }));
  });
  const image = () => {
    const trial = titling.picture();
    return trial === null || titling.before() ? undefined : urlOf(trial.from);
  };
  return (
    <View class="flex-1 p-4">
      <View class="flex-1 gap-3" onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}>
        <FileDrop
          class="aspect-video w-full overflow-hidden rounded-(--radius-card) outline-offset-2"
          over="outline-3 outline-accent"
          maxWidth={Math.max(200, (room().height - (titling.picture() === null ? WORDS : TRIED)) * (16 / 9))}
          onFiles={([file]) => tried(studio, file)}
        >
          <If when={rehearsal.player()} else={<Dark studio={studio} />}>{(player) => <Screen player={player()} image={image()} />}</If>
        </FileDrop>
        <If when={titling.picture()}>
          {(trial) => (
            <View testID="title-trial" class="gap-2">
              <Tried studio={studio} kind="bg" trial={trial()} />
              <View class="flex-row flex-wrap items-center gap-2">
                <Tabs
                  size="sm"
                  label={t("Which picture is shown")}
                  value={titling.before() ? "before" : "tried"}
                  items={[
                    { value: "before", label: t("As it is") },
                    { value: "tried", label: t("Tried") },
                  ]}
                  onChange={(which) => titling.before.set(which === "before")}
                />
                <View class="flex-1" />
                <Decision studio={studio} kind="bg" />
              </View>
            </View>
          )}
        </If>
        <If when={titling.picture() === null}>
          <Text class="text-note text-pretty text-muted-foreground">
            {studio.snapshot().ui_parts.title
              ? t("The game draws its own with %{title}. This is the player's.", { title: studio.snapshot().ui_parts.title! })
              : ownOf(studio, "bg") === null
                ? t("What a player sees first. It has no picture yet: drop one on it, or choose one.")
                : t("What a player sees first. Drop another picture on it to change it.")}
          </Text>
        </If>
      </View>
    </View>
  );
}

/** What is tried, and what would become another one with it. */
function Tried(props: { studio: Studio; kind: TitleKind; trial: Trial }): JSX.Element {
  return (
    <View class="min-w-0">
      <Text class="text-pretty text-body font-medium text-foreground">{t("“%{name}” is only tried here", { name: props.trial.name })}</Text>
      <Text class="text-note text-pretty text-muted-foreground">
        {ownOf(props.studio, props.kind) === null
          ? t("Nothing is written yet.")
          : t("Nothing is written yet. It would take the place of %{file}.", { file: split(ownOf(props.studio, props.kind)!).name })}
      </Text>
    </View>
  );
}

function Decision(props: { studio: Studio; kind: TitleKind }): JSX.Element {
  const { titling } = props.studio;
  return (
    <>
      <Button size="sm" variant="ghost" hint={t("The title screen stays as it is")} onPress={() => titling.cancel(props.kind)}>{t("Cancel")}</Button>
      <Button size="sm" variant="primary" onPress={() => void titling.apply(props.kind)}>{props.kind === "bg" ? t("Use this picture") : t("Use this music")}</Button>
    </>
  );
}

/** Plays a file of the game or of the computer, and stops it. */
function Play(props: { studio: Studio; file: string; name: string }): JSX.Element {
  const { listener } = props.studio;
  const on = () => listener.heard() === props.file;
  return (
    <IconButton
      size="sm"
      icon={on() ? "stop" : "play"}
      label={on() ? t("Stop %{name}", { name: props.name }) : t("Listen to %{name}", { name: props.name })}
      onPress={() => listener.toggle(props.file, { repeats: true })}
    />
  );
}

/** What the title screen is made of: the game's title, its picture, its music, and the icon of the game. */
export function TitleScreen(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const assets = () => studio.snapshot().assets;
  const { titling } = studio;
  const own = (kind: AssetKind) => ownOf(studio, kind);
  const others = () => assets().filter(({ kind, key }) => (kind === "bg" && key !== TITLE) || kind === "cg");
  const tunes = () => assets().filter(({ kind, key }) => kind === "bgm" && key !== TITLE);
  const pathOf = (file: string) => `${studio.snapshot().folder}/${file}`;
  const icon = () => {
    const file = studio.snapshot().manifest.icon;
    return file !== undefined && assets().some((asset) => asset.file === file) ? [{ url: studio.url(file) }] : [];
  };
  const takeIcon = async (from: string) => {
    const [placed] = await studio.replaceAsset("ui", "icon", from);
    if (placed !== undefined) studio.setManifest(["icon"], placed.file);
  };
  const bringIcon = async () => {
    const file = await pickAsset("ui");
    if (file !== null) void takeIcon(file);
  };
  return (
    <Sheet>
      <Section title={t("Picture")} hint={t("It fills the window, behind the title and the menu.")}>
        <View class="flex-row items-center gap-2">
          <Button icon="image" onPress={() => void choose(studio, "bg")}>
            {own("bg") === null ? t("Choose a picture…") : t("Choose another…")}
          </Button>
          <If when={own("bg") !== null}>
            <Button variant="ghost" onPress={() => studio.removeAssets([{ kind: "bg", key: TITLE }], t("The title picture"))}>{t("Take it away")}</Button>
          </If>
        </View>
        <If when={others().length > 0}>
          <View class="gap-1.5">
            <Text class="text-note text-faint">{t("Or a copy of one that is in the game")}</Text>
            <View class="flex-row flex-wrap gap-1.5">
              <Each of={others()} key={({ file }) => file}>
                {(asset) => (
                  <Base
                    accessibilityLabel={t("Try %{key} as the title picture", { key: spaced(asset().key) })}
                    accessibilityState={{ selected: titling.picture()?.from === pathOf(asset().file) }}
                    onPress={() => titling.try("bg", pathOf(asset().file))}
                    class={`rounded-(--radius-control) p-0.5 transition-colors duration-120 hover:bg-hover active:bg-press ${titling.picture()?.from === pathOf(asset().file) ? "bg-chosen outline-2 outline-accent" : ""} ${RING}`}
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
            <View class="gap-2">
              <If when={own("bgm")}>
                {(file) => (
                  <View class="h-8 flex-row items-center gap-1">
                    <Play studio={studio} file={file()} name={t("the title music")} />
                    <Text class="min-w-0 flex-1 truncate text-body text-foreground">{split(file()).name}</Text>
                    <Button size="sm" variant="ghost" onPress={() => studio.removeAssets([{ kind: "bgm", key: TITLE }], t("The title music"))}>{t("Take it away")}</Button>
                  </View>
                )}
              </If>
              <Button class="self-start" icon="music" onPress={() => void choose(studio, "bgm")}>
                {own("bgm") === null ? t("Choose music…") : t("Choose another…")}
              </Button>
              <If when={titling.music()}>
                {(trial) => (
                  <View testID="music-trial" class="gap-2 rounded-(--radius-control) border border-accent/45 bg-chosen p-2">
                    <View class="flex-row items-start gap-1.5">
                      <Play studio={studio} file={titling.heardAs(trial().from)} name={trial().name} />
                      <View class="min-w-0 flex-1"><Tried studio={studio} kind="bgm" trial={trial()} /></View>
                    </View>
                    <View class="flex-row flex-wrap items-center justify-end gap-2"><Decision studio={studio} kind="bgm" /></View>
                  </View>
                )}
              </If>
              <If when={tunes().length > 0}>
                <View class="gap-1">
                  <Text class="text-note text-faint">{t("Or a copy of some that is in the game")}</Text>
                  <View class="flex-row flex-wrap gap-1">
                    <Each of={tunes()} key={({ file }) => file}>
                      {(tune) => (
                        <View class={`h-8 max-w-full flex-row items-center rounded-(--radius-control) border border-border ${titling.music()?.from === pathOf(tune().file) ? "bg-chosen" : "bg-raised"}`}>
                          <Play studio={studio} file={tune().file} name={spaced(tune().key)} />
                          <Base
                            accessibilityLabel={t("Try %{key} as the title music", { key: spaced(tune().key) })}
                            onPress={() => titling.try("bgm", pathOf(tune().file))}
                            class={`h-full min-w-0 shrink justify-center rounded-(--radius-control) pr-2.5 pl-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
                          >
                            <Text class="truncate text-body text-foreground">{spaced(tune().key)}</Text>
                          </Base>
                        </View>
                      )}
                    </Each>
                  </View>
                </View>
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


function Screen(props: { player: Player; image?: string }): JSX.Element {
  const room = signal({ width: 0, height: 0 });
  return (
    <View
      role="image"
      accessibilityLabel={t("Title screen: %{title}", { title: props.player.game().title })}
      class={`flex-1 bg-stage ${storyFont(props.player.game().theme)}`}
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0}>
        <TitlePicture player={props.player} width={room().width} height={room().height} image={props.image} />
      </If>
    </View>
  );
}
