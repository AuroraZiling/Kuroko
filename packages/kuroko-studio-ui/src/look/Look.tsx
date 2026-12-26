import { type JSX, View } from "nsh";

import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Tabs } from "../ui";
import { t } from "../words";
import { Again } from "./Again";
import type { Arranging } from "./arranging";
import { HudPanel } from "./Hud";
import { Screens } from "./Screens";
import { Theme } from "./Theme";
import { TitleScreen } from "./TitleScreen";

/** What the look of the game is set with. Beside it is what players see, and every change at once. */
export function Look(props: { studio: Studio; rehearsal: Rehearsal; arranging: Arranging }): JSX.Element {
  const { studio, rehearsal } = props;
  const { lookPart: part } = studio;
  return (
    <View class="flex-1">
      <View class="h-9 flex-row border-b border-border px-3">
        <Tabs
          look="line"
          size="sm"
          label={t("Part of the look")}
          value={part()}
          onChange={(part) => studio.openLook(part, true)}
          items={[
            { value: "theme", label: t("Theme") },
            { value: "title", label: t("Title screen") },
            { value: "screens", label: t("Arrangement") },
            { value: "screen", label: t("HUD") },
            { value: "again", label: t("Reading again") },
          ]}
        />
      </View>
      <If when={part() === "theme"}>
        <Theme studio={studio} rehearsal={rehearsal} />
      </If>
      <If when={part() === "title"}>
        <TitleScreen studio={studio} />
      </If>
      <If when={part() === "screens"}>
        <Screens studio={studio} arranging={props.arranging} />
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
