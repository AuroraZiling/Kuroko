import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { type Commands, Icon, Menu, PRESSABLE, RING, Tooltip } from "../ui";
import { t } from "../words";

export interface PlayButtonProps {
  /** The other ways to play it. */
  commands: Commands;
  /** Plays the game in this window. */
  onPlay: () => void;
}

const FACE = "bg-accent hover:bg-accent/90 active:bg-accent/80";

/** Plays the game: in this window, or in one of its own. */
export function PlayButton(props: PlayButtonProps): JSX.Element {
  return (
    <View class="flex-row items-center">
      <Base
        accessibilityLabel={t("Play the game")}
        onPress={() => props.onPlay()}
        class={`h-8 flex-row items-center gap-1.5 rounded-l-(--radius-control) pr-3 pl-2.5 ${PRESSABLE} ${FACE}`}
      >
        <Icon name="play" size="sm" class="tint-accent-foreground" />
        <Text class="text-body font-semibold text-accent-foreground">{t("Play")}</Text>
        <Tooltip label={t("Instant Play, from the title")} keys="f5" />
      </Base>
      <Menu
        align="end"
        commands={props.commands}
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
