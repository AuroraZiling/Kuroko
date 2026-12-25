import { type JSX, View } from "nsh";

import { Assets } from "../library/Assets";
import { Outline } from "../script/Outline";
import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import type { DrawerPart, Studio } from "../studio";
import { Tabs } from "../ui";
import { t } from "../words";
import { Faces } from "../world/Faces";
import { Kept } from "./Kept";

/** Beside the script: the way through the story, and what is put into it. */
export function Drawer(props: { studio: Studio; rehearsal: Rehearsal; playtest: Playtest }): JSX.Element {
  const { studio, rehearsal, playtest } = props;
  const at = (part: DrawerPart) => studio.drawer() === part;
  return (
    <View class="flex-1 bg-background">
      <View class="h-9 flex-row border-b border-border px-2">
        <Tabs
          look="line"
          size="sm"
          label={t("Drawer")}
          value={studio.drawer()}
          onChange={studio.drawer.set}
          items={[
            { value: "outline", label: t("Outline") },
            { value: "cast", label: t("Cast") },
            { value: "assets", label: t("Assets") },
          ]}
        />
      </View>
      <Kept shown={at("outline")}>{() => <Outline studio={studio} />}</Kept>
      <Kept shown={at("cast")}>{() => <Faces studio={studio} />}</Kept>
      <Kept shown={at("assets")}>{() => <Assets studio={studio} rehearsal={rehearsal} playtest={playtest} />}</Kept>
    </View>
  );
}
