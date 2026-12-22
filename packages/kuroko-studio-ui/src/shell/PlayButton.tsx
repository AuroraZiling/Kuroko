import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Playtest } from "../stage/playtest";
import { type Commands, Icon, Menu, PRESSABLE, RING, Tooltip } from "../ui";

/** Plays the game in a window of its own. */
export function PlayButton(props: { playtest: Playtest }): JSX.Element {
  const { playtest } = props;
  const busy = () => playtest.state() === "preparing" || playtest.state() === "leaving";
  const running = () => playtest.state() === "running";
  const words = () => (busy() ? (playtest.state() === "leaving" ? "Closing" : playtest.doing()) : running() ? "Stop" : "Play");
  const commands = (): Commands => [
    { label: "Play from the title", icon: "play", keys: "f5", disabled: busy(), run: () => void playtest.start() },
    { label: "Play from this line", icon: "next", keys: "shift+f5", disabled: busy(), run: () => void playtest.start(true) },
    null,
    { label: "Stop the game", icon: "stop", disabled: !running(), run: () => void playtest.stop() },
  ];
  return (
    <View class="flex-row items-center">
      <Base
        accessibilityLabel={running() ? "Stop the game" : `Play the game${busy() ? `: ${words()}` : ""}`}
        accessibilityLiveRegion="polite"
        disabled={busy()}
        onPress={() => void (running() ? playtest.stop() : playtest.start())}
        class={`h-7 max-w-60 flex-row items-center gap-1.5 rounded-l-(--radius-control) pr-2.5 pl-2 ${PRESSABLE} ${running() ? "bg-foreground hover:bg-foreground/90" : "bg-accent hover:bg-accent/90 active:bg-accent/80"}`}
      >
        <Icon name={running() ? "stop" : "play"} size="sm" class={running() ? "tint-background" : "tint-accent-foreground"} />
        <Text class={`truncate text-xs font-semibold ${running() ? "text-background" : "text-accent-foreground"}`}>{words()}</Text>
        <Tooltip label={running() ? "Stop the game" : "Play the whole game in a window of its own"} keys={running() ? undefined : "f5"} />
      </Base>
      <Menu
        align="end"
        commands={commands()}
        trigger={
          <View
            accessibilityLabel="Ways to play"
            class={`ml-px h-7 w-6 items-center justify-center rounded-r-(--radius-control) transition-colors duration-120 ${running() ? "bg-foreground hover:bg-foreground/90" : "bg-accent hover:bg-accent/90 active:bg-accent/80"} ${RING}`}
          >
            <Icon name="chevronDown" size="sm" class={running() ? "tint-background" : "tint-accent-foreground"} />
          </View>
        }
      />
    </View>
  );
}
