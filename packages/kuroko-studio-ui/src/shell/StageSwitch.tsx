import type { JSX } from "nsh";

import { stageOpen, toggleStage } from "../arrangement";
import type { Studio } from "../studio";
import { IconButton } from "../ui";
import { t } from "../words";

/** Shows the stage or hides it. It stands at the edge of the page that the stage is beside. */
export function StageSwitch(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <IconButton
      icon="panelRight"
      size="sm"
      label={stageOpen(studio) ? t("Hide the stage") : t("Show the stage")}
      keys="mod+shift+b"
      onPress={() => toggleStage(studio)}
    />
  );
}
