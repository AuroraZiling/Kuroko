import { type JSX, Scroll, Text, View } from "nsh";

import { StageSwitch } from "../shell/StageSwitch";
import type { Studio } from "../studio";
import { IconButton } from "../ui";
import { t } from "../words";
import type { Reviewing } from "./reviewing";
import { TextForm } from "./TextForm";
import { reviewed } from "./tongues";
import { VoiceForm } from "./VoiceForm";

/** Below the stage: what is open in the list beside it, in full, and the way to the next. */
export function Review(props: { studio: Studio; reviewing: Reviewing }): JSX.Element {
  const { studio, reviewing } = props;
  const queue = () => reviewing.queue();
  const at = () => queue()?.at() ?? null;
  const count = () => queue()?.count() ?? 0;
  return (
    <View class={`min-h-0 flex-1 ${studio.staged() ? "border-t border-border" : ""}`} testID="review">
      <View class="h-12 flex-row items-center gap-1 pr-3 pl-4">
        <Text class="flex-1 truncate text-note text-muted-foreground tabular-nums">
          {at() === null ? t("%{count} in the list", { count: count() }) : t("%{number} of %{count} in the list", { number: at()! + 1, count: count() })}
        </Text>
        <IconButton icon="up" size="sm" label={t("The one before")} keys="mod+shift+enter" placement="top" disabled={count() === 0 || at() === 0} onPress={() => queue()?.step(-1)} />
        <IconButton icon="down" size="sm" label={t("The next one")} keys="mod+enter" placement="top" disabled={count() === 0 || at() === count() - 1} onPress={() => queue()?.step(1)} />
        <View class="w-1" />
        <StageSwitch studio={studio} />
      </View>
      <Scroll class="flex-1">
        <View class="px-4 pt-1 pb-5">
          <If when={reviewed(studio) === "texts" ? reviewing.language() : null}>
            {(language) => <TextForm studio={studio} queue={reviewing.texts} tag={language().tag} name={language().name} />}
          </If>
          <If when={reviewed(studio) === "voices"}>
            <VoiceForm studio={studio} queue={reviewing.voices} />
          </If>
        </View>
      </Scroll>
    </View>
  );
}
