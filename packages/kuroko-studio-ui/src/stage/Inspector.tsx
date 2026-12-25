import { type JSX, Scroll, View } from "nsh";

import { Details } from "../script/Details";
import type { Studio } from "../studio";
import { t } from "../words";
import { Now } from "./Now";
import type { Rehearsal } from "./rehearsal";

/** Below the stage: what the passage at the caret is made of, and who and what is on the stage there. */
export function Inspector(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  return (
    <View
      class="flex-1 border-t border-border"
      role="group"
      accessibilityLabel={t("Details")}
      onKeyDown={({ key, defaultPrevented }) => {
        if (key === "Escape" && !defaultPrevented) studio.toCaret();
      }}
    >
      <Scroll class="flex-1">
        <View class="gap-5 px-4 pt-3 pb-6">
          <Details studio={studio} />
          <Now studio={studio} rehearsal={rehearsal} />
        </View>
      </Scroll>
    </View>
  );
}
