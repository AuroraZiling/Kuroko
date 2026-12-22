import { type JSX, Text, View, windowSize } from "nsh";
import { Dialog } from "nsh/base";

import type { PageName, Player } from "../player";
import { motion } from "../theme";
import { Button, FrameContext, IconButton, type IconName, InterfaceFrame, Presence, Settle, Tabs, Toaster, useInsets } from "../ui";
import { Backlog } from "./Backlog";
import { Gallery } from "./Gallery";
import { Saves } from "./Saves";
import { Settings } from "./Settings";

const PAGES: Readonly<Record<PageName, { label: string; icon: IconName }>> = {
  save: { label: "Save", icon: "save" },
  load: { label: "Load", icon: "load" },
  backlog: { label: "Backlog", icon: "backlog" },
  settings: { label: "Settings", icon: "settings" },
  gallery: { label: "Gallery", icon: "gallery" },
};

export interface MenuProps {
  player: Player;
  /** The player has a window of its own, which it may make full screen. */
  ownWindow: boolean;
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
      accessibilityLabel={PAGES[page()].label}
      onOpenChange={({ open }) => !open && player.closePage()}
      class="flex-1 bg-background"
    >
      <InterfaceFrame rect={{ x: 0, y: 0, width: windowSize().width, height: windowSize().height }}>
        <MenuLayout
          player={player}
          title={PAGES[page()].label}
          rail={
            <Tabs
              label="Menu"
              variant={FrameContext()().compact ? "row" : "rail"}
              items={names().map((value) => ({ value, ...PAGES[value] }))}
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
        Title screen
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
              <IconButton icon="close" label={inStory() ? "Back to the story" : "Close"} onPress={() => player.closePage()} />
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
