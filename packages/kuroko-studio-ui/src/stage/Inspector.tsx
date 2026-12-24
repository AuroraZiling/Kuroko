import { type JSX, Scroll, Text, View } from "nsh";

import { Details } from "../script/Details";
import type { Studio } from "../studio";
import { t } from "../words";

/** What the passage at the caret is made of, below the stage. */
export function Inspector(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <View
      class="mx-4 flex-1 border-t border-border"
      role="group"
      accessibilityLabel={t("Details")}
      onKeyDown={({ key, defaultPrevented }) => {
        if (key === "Escape" && !defaultPrevented) studio.toCaret();
      }}
    >
      <Scroll class="flex-1">
        <View class="py-4">
          <Details studio={studio}>
            <Text class="text-center text-note text-pretty text-faint">
              {t("Put the caret in a line somebody says, or on something that is staged, to change how it is done.")}
            </Text>
          </Details>
        </View>
      </Scroll>
    </View>
  );
}
