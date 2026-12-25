import { type JSX, View } from "nsh";

import { arrange, type Arrangement, arrangement } from "../arrangement";
import type { Studio } from "../studio";
import { type Commands, Icon, Menu, RING, Tooltip } from "../ui";
import { t, w } from "../words";

const WAYS: { value: Arrangement; label: string; about: string; keys?: string }[] = [
  { value: "writing", label: w("Writing"), about: w("The page has the most room") },
  { value: "rehearsal", label: w("Rehearsal"), about: w("The stage has the most room") },
  { value: "focus", label: w("Focus"), about: w("Only the page, until you want the rest back"), keys: "mod+shift+f" },
];

/** How the window is shared between the page and what is beside it. */
export function ArrangeMenu(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const commands = (): Commands =>
    WAYS.map(({ value, label, about, keys }) => ({
      label: t(label),
      about: t(about),
      keys,
      checked: arrangement(studio) === value,
      run: () => arrange(studio, value),
    }));
  return (
    <Menu
      align="end"
      commands={commands()}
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
