import { type JSX, keymap, Text, View } from "nsh";
import { TitleBar } from "nsh/base";

import { Button } from "../ui";
import { t } from "../words";

export interface PlayBarProps {
  /** The game's. */
  title: string;
  /** What is to be known of this way to play it. */
  about: string;
  onStop: () => void;
  /** What else can be done with it, at the end. */
  children?: JSX.Element;
}

/**
 * Studio's bar over a game that is played: the way back. The game wears its own theme then, so the bar keeps to what
 * no game has: Studio's font, and the tokens of popups and of the accent.
 */
export function PlayBar(props: PlayBarProps): JSX.Element {
  return (
    <TitleBar class="h-12 flex-row items-center gap-3 bg-popover font-[family-name:sans-serif]">
      <View class="flex-1 flex-row items-center gap-2 pl-2">
        <Button variant="primary" size="sm" icon="previous" onPress={props.onStop}>
          {t("Back to Studio")}
        </Button>
        <Text class="text-note text-faint">{keymap.label("shift+f5")}</Text>
      </View>
      <View class="max-w-120 items-center">
        <Text class="max-w-full truncate text-body font-semibold text-popover-foreground">{props.title}</Text>
        <Text class="max-w-full truncate text-note text-faint">{props.about}</Text>
      </View>
      <View class="flex-1 flex-row items-center justify-end pr-3">{props.children}</View>
    </TitleBar>
  );
}
