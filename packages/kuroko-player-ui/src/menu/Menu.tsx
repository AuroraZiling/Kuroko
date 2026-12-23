import { type JSX, type Size, Text, View } from "nsh";
import { Dialog } from "nsh/base";
import { t } from "nsh/i18n";

import type { PageName, Player } from "../player";
import { motion } from "../theme";
import { Button, FrameContext, IconButton, type IconName, InterfaceFrame, Presence, Settle, Tabs, Toaster, useInsets } from "../ui";
import { Backlog } from "./Backlog";
import { Gallery } from "./Gallery";
import { Saves } from "./Saves";
import { Settings } from "./Settings";

const ICONS: Readonly<Record<PageName, IconName>> = { save: "save", load: "load", backlog: "backlog", settings: "settings", gallery: "gallery" };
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
  const names = (): PageName[] => {
    const story: PageName[] = player.screen() === "story" ? ["save", "load", "backlog", "settings"] : ["load", "settings"];
    return player.game().gallery ? [...story, "gallery"] : story;
  };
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
    }
  };
  return (
    <Dialog
      open={player.page() !== null}
      animation="fade"
      accessibilityLabel={nameOf(page())}
      onOpenChange={({ open }) => !open && player.closePage()}
      // The bar is above, and comes last: the focus starts in the menu.
      class="flex-1 flex-col-reverse bg-background"
    >
      <View class="flex-1">
        <InterfaceFrame rect={{ x: 0, y: 0, ...props.size }}>
          <MenuLayout
            player={player}
            title={nameOf(page())}
            rail={
              <Tabs
                label={t("menu.label")}
                variant={FrameContext()().compact ? "row" : "rail"}
                items={names().map((value) => ({ value, label: nameOf(value), icon: ICONS[value] }))}
                value={page()}
                onChange={(value) => player.openPage(value)}
              />
            }
          >
            <Each of={[page()]} key={(name) => name}>
              {(name) => (
                <Presence when duration={motion.fast} class="flex-1">
                  {content(name())}
                </Presence>
              )}
            </Each>
          </MenuLayout>
          <Toaster message={player.notice()} />
        </InterfaceFrame>
      </View>
      {props.bar?.()}
    </Dialog>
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
            <Text role="header" class="text-2xl font-semibold text-foreground">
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
