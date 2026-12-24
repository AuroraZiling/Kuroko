import { computed, type JSX, type Size, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import { headingFont } from "../fonts";
import { menuPages, OwnPart, partProps } from "../parts";
import type { PageName, Player } from "../player";
import type { GalleryView, GlossaryView, MenuProps as OwnMenuProps, PastLine, SavedGame } from "../runtime/game-ui";
import { StageRenderer } from "../stage/StageRenderer";
import { plain } from "../text";
import { motion } from "../theme";
import { Button, FrameContext, IconButton, type IconName, InterfaceFrame, Presence, Settle, Tabs, Toaster, useInsets } from "../ui";
import { Backlog } from "./Backlog";
import { Gallery } from "./Gallery";
import { Glossary } from "./Glossary";
import { Saves, stageOf } from "./Saves";
import { Settings } from "./Settings";

const ICONS: Readonly<Record<PageName, IconName>> = { save: "save", load: "load", backlog: "backlog", settings: "settings", gallery: "gallery", glossary: "glossary" };
const nameOf = (page: PageName) => t(`page.${page}`);

export interface MenuProps {
  player: Player;
  /** How large the player is in the window. */
  size: Size;
  /** The player has a window of its own, which it may make full screen. */
  ownWindow: boolean;
  /** What the host shows above the player. */
  bar?: () => JSX.Element;
}

/** The menu over the story or the title: one page at a time, and a rail to the others. */
export function Menu(props: MenuProps) {
  const { player } = props;
  // The page stays while the menu goes away.
  let last: PageName = "settings";
  const page = () => (last = player.page() ?? last);
  const content = (name: PageName): JSX.Element => {
    switch (name) {
      case "save":
        return <Saves player={player} mode="save" />;
      case "load":
        return <Saves player={player} mode="load" />;
      case "backlog":
        return <Backlog player={player} />;
      case "settings":
        return <Settings player={player} ownWindow={props.ownWindow} />;
      case "gallery":
        return <Gallery player={player} />;
      case "glossary":
        return <Glossary player={player} />;
    }
  };
  // Of its own, not read in the dialog: a dialog told again that it is open makes everything in it anew.
  const isOpen = computed(() => player.page() !== null);
  const shown = () => (
    <Each of={[page()]} key={(name) => name}>
      {(name) => (
        <Presence when duration={motion.fast} class="flex-1">
          {content(name())}
        </Presence>
      )}
    </Each>
  );
  const builtIn = () => (
    <MenuLayout
      player={player}
      title={nameOf(page())}
      rail={
        <Tabs
          label={t("menu.label")}
          variant={FrameContext()().compact ? "row" : "rail"}
          items={menuPages(player).map(({ id, label }) => ({ value: id, label, icon: ICONS[id] }))}
          value={page()}
          onChange={(value) => player.openPage(value)}
        />
      }
    >
      {shown()}
    </MenuLayout>
  );
  const Own = player.custom.menu;
  return (
    <Dialog
      open={isOpen()}
      animation="fade"
      accessibilityLabel={nameOf(page())}
      onOpenChange={({ open }) => !open && player.closePage()}
      // The bar is above, and comes last: the focus starts in the menu.
      class={`flex-1 flex-col-reverse ${Own === null ? "bg-background" : ""}`}
    >
      <View class="flex-1">
        <InterfaceFrame rect={{ x: 0, y: 0, ...props.size }}>
          {Own === null ? (
            builtIn()
          ) : (
            <OwnPart player={player} part="menu" fallback={() => <View class="flex-1 bg-background">{builtIn()}</View>}>
              <OwnMenu player={player} page={page} content={shown} />
            </OwnPart>
          )}
          <Toaster message={player.notice()} />
        </InterfaceFrame>
      </View>
      {props.bar?.()}
    </Dialog>
  );
}

/** The menu the game brings, over the story or the title screen as they are. */
function OwnMenu(props: { player: Player; page: () => PageName; content: () => JSX.Element }) {
  const { player } = props;
  const Own = player.custom.menu!;
  const own = partProps(player, FrameContext());
  const saves = (): SavedGame[] =>
    [...player.saves().values()].map((save) => ({
      slot: save.slot,
      time: save.timestamp_ms,
      scene: save.scene_title,
      summary: save.summary,
      note: save.note,
      locked: save.locked,
      picture(width) {
        const stage = stageOf(save);
        const height = stage === null ? (width * 9) / 16 : (width * stage.height) / stage.width;
        return (
          <View class="overflow-hidden bg-stage" style={{ width, height }}>
            {stage !== null && (
              <StageRenderer state={{ snapshot: stage, cues: [], instant: true }} url={player.url} width={width} height={height} programs={player.game().effects} paused />
            )}
          </View>
        );
      },
    }));
  const backlog = (): PastLine[] => {
    player.view();
    return player.backlog().map(({ speaker, runs, voice, steps }) => ({
      speaker: speaker?.name ?? null,
      text: plain(runs),
      replay: voice?.path ? () => player.replayVoice(voice) : null,
      back: steps > 0 ? () => player.rollback(steps) : null,
    }));
  };
  const gallery = (): GalleryView => {
    player.view();
    const { images, groups, endings, music, music_count } = player.gallery();
    return {
      endings,
      music,
      musicCount: music_count,
      groups,
      images: images.map(({ path, description, unlocked }) => ({
        // Only for one that is shown: there may be hundreds.
        get picture() {
          return unlocked && path !== null ? player.url(path) : null;
        },
        description: unlocked ? description : null,
        unlocked,
      })),
    };
  };
  const glossary = (): GlossaryView => {
    player.view();
    player.game();
    const { entries, count } = player.glossary();
    const keys = entries.map(({ key }) => key);
    return {
      count,
      entries: entries.map(({ key, title, paragraphs }) => ({ title, text: paragraphs.map(plain), open: () => player.look(key, keys) })),
    };
  };
  const actions: Pick<OwnMenuProps, "close" | "toTitle" | "save" | "load" | "remove" | "mark" | "playMusic" | "setPreferences"> = {
    close: () => player.closePage(),
    toTitle: () => player.askTitle(),
    save: (slot) => void player.save(slot),
    load: (slot) => player.askLoad(slot),
    remove: (slot) => void player.deleteSave(slot),
    mark: (slot, mark) => void player.markSave(slot, mark),
    playMusic: (key) => player.playMusic(player.gallery().music.find((piece) => piece.key === key) ?? null),
    setPreferences: (change) => player.setPreferences(change),
  };
  return (
    <Own
      {...own}
      {...actions}
      page={props.page}
      pages={() => menuPages(player)}
      content={props.content}
      inStory={() => player.screen() === "story"}
      saves={saves}
      backlog={backlog}
      gallery={gallery}
      glossary={glossary}
      playing={() => player.music()?.key ?? null}
      preferences={() => player.preferences()}
    />
  );
}

function MenuLayout(props: { player: Player; title: string; rail: JSX.Element; children: JSX.Element }) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  const inStory = () => player.screen() === "story";
  const leave = () => (
    <If when={inStory()}>
      <Button variant="ghost" icon="home" class="self-start" onPress={() => player.askTitle()}>
        {t("menu.title")}
      </Button>
    </If>
  );
  const padding = () => ({
    paddingTop: Math.max(24, insets().top),
    paddingBottom: insets().bottom,
    paddingLeft: Math.max(frame().compact ? 20 : 32, insets().left),
    paddingRight: Math.max(frame().compact ? 20 : 32, insets().right),
  });
  return (
    <Settle from={0.985} class="flex-1">
      <View class={`flex-1 ${frame().compact ? "gap-4" : "flex-row gap-8"}`} style={padding()}>
        <If when={!frame().compact}>
          <View class="w-56 gap-6 pb-6">
            <Text class="h-11 px-4 text-base font-semibold leading-11 text-muted-foreground" style={{ numberOfLines: 1 }}>
              {player.game().title}
            </Text>
            <View class="flex-1">{props.rail}</View>
            {leave()}
          </View>
        </If>
        <View class="flex-1 gap-4">
          <View class="h-11 flex-row items-center justify-between">
            <Text role="header" class="text-2xl font-semibold text-foreground" style={{ fontFamily: headingFont(player) }}>
              {props.title}
            </Text>
            <View class="flex-row gap-2">
              <If when={frame().compact}>{leave()}</If>
              <IconButton icon="close" label={inStory() ? t("menu.back") : t("menu.close")} onPress={() => player.closePage()} />
            </View>
          </View>
          <If when={frame().compact}>
            <View>{props.rail}</View>
          </If>
          {props.children}
        </View>
      </View>
    </Settle>
  );
}
