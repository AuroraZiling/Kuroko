import { type JSX, View } from "nsh";

import type { Studio } from "../studio";
import { Icon, Menu, RING, Tooltip } from "../ui";
import { t } from "../words";
import { arranging } from "./commands";

/** How the window is shared between the page and what is beside it. */
export function ArrangeMenu(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <Menu
      align="end"
      commands={arranging(studio)}
      trigger={
        <View
          accessibilityLabel={t("Arrange the window")}
          class={`size-7 items-center justify-center rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <Icon name="columns" size="sm" />
          <Tooltip label={t("Arrange the window")} />
        </View>
      }
    />
  );
}
