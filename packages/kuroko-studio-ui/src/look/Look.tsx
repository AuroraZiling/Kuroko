import { type JSX, View } from "nsh";

import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Tabs } from "../ui";
import { t } from "../words";
import { Again } from "./Again";
import { HudPanel } from "./Hud";
import { Screens } from "./Screens";
import { Theme } from "./Theme";
import { TitleScreen } from "./TitleScreen";

/** How the game looks to its players. The stage beside it shows every change. */
export function Look(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const { lookPart: part } = studio;
  return (
    <View class="flex-1">
      <View class="h-12 flex-row items-center border-b border-border px-3">
        <Tabs
          label={t("Part of the look")}
          value={part()}
          onChange={part.set}
          items={[
            { value: "theme", label: t("Theme") },
            { value: "title", label: t("Title screen") },
            { value: "screens", label: t("Arrangement") },
            { value: "screen", label: t("Values on screen") },
            { value: "again", label: t("Reading again") },
          ]}
        />
      </View>
      <If when={part() === "theme"}>
        <Theme studio={studio} rehearsal={rehearsal} />
      </If>
      <If when={part() === "title"}>
        <TitleScreen studio={studio} rehearsal={rehearsal} />
      </If>
      <If when={part() === "screens"}>
        <Screens studio={studio} />
      </If>
      <If when={part() === "screen"}>
        <HudPanel studio={studio} />
      </If>
      <If when={part() === "again"}>
        <Again studio={studio} />
      </If>
    </View>
  );
}
