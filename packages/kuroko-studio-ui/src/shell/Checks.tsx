import { type JSX, View } from "nsh";

import { Problems, problemsOf, Unresolved } from "../script/Problems";
import { remember } from "../settings";
import type { Studio } from "../studio";
import { IconButton, Tabs } from "../ui";
import { t } from "../words";

/** What is wrong with the game, and what it still lacks. It stays open while the writer goes from one to the next. */
export function Checks(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const numbered = (words: string, count: number) => (count === 0 ? words : `${words} ${count}`);
  return (
    <View class="flex-1">
      <View class="h-12 flex-row items-center justify-between pr-2 pl-3">
        <Tabs
          label={t("What to look at")}
          value={studio.checks()}
          onChange={studio.checks.set}
          items={[
            { value: "problems", label: numbered(t("Problems"), problemsOf(studio).length) },
            { value: "missing", label: numbered(t("Missing files"), studio.snapshot().unresolved.length) },
          ]}
        />
        <IconButton icon="close" size="sm" label={t("Close the problems")} onPress={() => remember({ problems: false })} />
      </View>
      <If when={studio.checks() === "problems"} else={<Unresolved studio={studio} />}>
        <Problems studio={studio} />
      </If>
    </View>
  );
}
