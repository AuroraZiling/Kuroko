import { type JSX, Scroll, type Signal, View } from "nsh";

import { ExportPanel } from "../look/Export";
import { Exports } from "../look/exports";
import type { Studio } from "../studio";
import { ButtonFace, Popover } from "../ui";
import { t } from "../words";

/** The way to the players: the game's title, and its exports. They go on while this is closed. */
export function Share(props: { studio: Studio; open: Signal<boolean> }): JSX.Element {
  const { studio, open } = props;
  const exports = new Exports(studio);
  exports.watched = open;
  return (
    <Popover
      label={t("Export the game")}
      align="end"
      open={open()}
      onOpenChange={open.set}
      trigger={<ButtonFace icon="export" size="sm">{exports.doing() === null ? t("Export") : t("Exporting…")}</ButtonFace>}
    >
      <Scroll class="max-h-140">
        <View class="w-120 p-1.5">
          <ExportPanel studio={studio} exports={exports} onLeave={() => open.set(false)} />
        </View>
      </Scroll>
    </Popover>
  );
}
