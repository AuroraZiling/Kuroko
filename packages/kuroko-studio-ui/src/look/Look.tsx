import { type JSX, signal, View } from "nsh";

import type { Studio } from "../studio";
import { Tabs } from "../ui";
import { HudPanel } from "./Hud";
import { Theme } from "./Theme";

/** How the game looks to its players. The stage beside it shows every change. */
export function Look(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const part = signal<"theme" | "screen">("theme");
  return (
    <View class="flex-1">
      <View class="h-12 flex-row items-center border-b border-border px-3">
        <Tabs
          label="Part of the look"
          value={part()}
          onChange={part.set}
          items={[
            { value: "theme", label: "Theme" },
            { value: "screen", label: "On screen" },
          ]}
        />
      </View>
      <If when={part() === "theme"} else={<HudPanel studio={studio} />}>
        <Theme studio={studio} />
      </If>
    </View>
  );
}
