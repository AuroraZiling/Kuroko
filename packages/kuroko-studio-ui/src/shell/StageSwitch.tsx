import type { JSX } from "nsh";

import { remember, settings } from "../settings";
import { IconButton } from "../ui";
import { t } from "../words";

/** Shows the stage or hides it. It stands at the edge of the page that the stage is beside. */
export function StageSwitch(): JSX.Element {
  return (
    <IconButton
      icon="panelRight"
      size="sm"
      label={settings().stage ? t("Hide the stage") : t("Show the stage")}
      keys="mod+shift+b"
      onPress={() => remember({ stage: !settings().stage })}
    />
  );
}
