import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Playtest } from "../stage/playtest";
import { type Commands, Icon, Menu, PRESSABLE, RING, Tooltip } from "../ui";
import { t } from "../words";

export interface PlayButtonProps {
  playtest: Playtest;
  /** Plays the game in this window; with `here`, from the line at the caret. */
  onPlay: (here?: boolean) => void;
}

const FACE = "bg-accent hover:bg-accent/90 active:bg-accent/80";

/** Plays the game: in this window, or in one of its own. */
export function PlayButton(props: PlayButtonProps): JSX.Element {
  const { playtest } = props;
  const running = () => playtest.state() === "running";
  const busy = () => !running() && playtest.state() !== "off";
  const commands = (): Commands => [
    { label: t("Play from the title"), icon: "play", keys: "f5", run: () => props.onPlay() },
    { label: t("Play from this line"), icon: "next", keys: "shift+f5", run: () => props.onPlay(true) },
    null,
    { label: t("In a window of its own, from the title"), icon: "screen", disabled: busy(), run: () => void playtest.start() },
    { label: t("In a window of its own, from this line"), disabled: busy(), run: () => void playtest.start(true) },
    { label: t("Close the game's window"), icon: "stop", disabled: !running(), run: () => void playtest.stop() },
  ];
  return (
    <View class="flex-row items-center">
      <Base
        accessibilityLabel={t("Play the game")}
        onPress={() => props.onPlay()}
        class={`h-8 flex-row items-center gap-1.5 rounded-l-(--radius-control) pr-3 pl-2.5 ${PRESSABLE} ${FACE}`}
      >
        <Icon name="play" size="sm" class="tint-accent-foreground" />
        <Text class="text-body font-semibold text-accent-foreground">{t("Play")}</Text>
        <Tooltip label={t("Play the game here, from its title")} keys="f5" />
      </Base>
      <Menu
        align="end"
        commands={commands()}
        trigger={
          <View
            accessibilityLabel={t("Ways to play")}
            class={`ml-px h-8 w-7 items-center justify-center rounded-r-(--radius-control) transition-colors duration-120 ${FACE} ${RING}`}
          >
            <Icon name="chevronDown" size="sm" class="tint-accent-foreground" />
          </View>
        }
      />
    </View>
  );
}
