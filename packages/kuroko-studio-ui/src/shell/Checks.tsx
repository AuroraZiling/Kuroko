import { type JSX, signal, untracked, View } from "nsh";
import { follow } from "kuroko-player-ui";

import { Problems, problemsOf, Unresolved } from "../script/Problems";
import { remember, settings } from "../settings";
import type { Studio } from "../studio";
import { IconButton, Tabs } from "../ui";

/** What is wrong with the game, and what it still lacks. It stays open while the writer goes from one to the next. */
export function Checks(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const wrong = () => problemsOf(studio).length;
  const missing = () => studio.snapshot().unresolved.length;
  const worth = () => (wrong() === 0 && missing() > 0 ? "missing" : "problems");
  const part = signal<"problems" | "missing">(untracked(worth));
  // It opens on what there is to look at; closed, it is only out of view.
  follow(
    () => settings().problems,
    (open) => open && part.set(untracked(worth)),
  );
  const numbered = (words: string, count: number) => (count === 0 ? words : `${words} ${count}`);
  return (
    <View class="flex-1">
      <View class="h-12 flex-row items-center justify-between pr-2 pl-3">
        <Tabs
          label="What to look at"
          value={part()}
          onChange={part.set}
          items={[
            { value: "problems", label: numbered("Problems", wrong()) },
            { value: "missing", label: numbered("Missing files", missing()) },
          ]}
        />
        <IconButton icon="close" size="sm" label="Close the problems" onPress={() => remember({ problems: false })} />
      </View>
      <If when={part() === "problems"} else={<Unresolved studio={studio} />}>
        <Problems studio={studio} />
      </If>
    </View>
  );
}
