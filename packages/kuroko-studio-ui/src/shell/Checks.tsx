import { type JSX, View } from "nsh";

import { Problems, Unresolved } from "../script/Problems";
import type { Studio } from "../studio";
import { Button, IconButton, Tabs } from "../ui";
import { t } from "../words";

/**
 * What is wrong with the game, and what it still lacks, below the page while the writer wants it: it stays open while they
 * go from one to the next. How many there are the status bar says.
 */
export function Checks(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  return (
    <View class="flex-1">
      <View class="h-11 flex-row items-center gap-1 pr-2 pl-3">
        <Tabs
          look="line"
          size="sm"
          label={t("What to look at")}
          value={studio.checks()}
          onChange={studio.checks.set}
          items={[
            { value: "problems", label: t("Problems") },
            { value: "missing", label: t("Missing assets") },
          ]}
        />
        <View class="flex-1" />
        <If when={studio.view() === "write" && studio.motion.opened()}>
          {() => (
            <Button size="sm" variant="ghost" icon="effect" onPress={() => studio.checking.set(false)}>{t("Back to the movement")}</Button>
          )}
        </If>
        <IconButton icon="close" size="sm" label={t("Close the problems")} onPress={() => studio.checking.set(false)} />
      </View>
      <If when={studio.checks() === "problems"} else={<Unresolved studio={studio} />}>
        <Problems studio={studio} />
      </If>
    </View>
  );
}
