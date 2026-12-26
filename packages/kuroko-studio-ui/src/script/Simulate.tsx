import { type JSX, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Json, OwnCall } from "../native/types";
import type { Studio } from "../studio";
import { Button, Icon, PRESSABLE } from "../ui";
import { t } from "../words";
import { Answers } from "./Answers";
import { answerTitle } from "./ways";

const shown = (value: Json | undefined): string => (value === undefined || value === null ? "–" : typeof value === "object" ? JSON.stringify(value) : String(value));

/** What one of the game's screens can answer, to see on the stage where each leads. No file is changed by it. */
export function Simulate(props: { studio: Studio; call: OwnCall }): JSX.Element {
  const { studio } = props;
  const editing = signal(false);
  const outcome = () => studio.simulation?.outcome() ?? null;
  const same = (value: Json) => outcome() !== null && JSON.stringify(outcome()!.value) === JSON.stringify(value);
  const run = (value: Json) => {
    const caret = studio.caret();
    if (caret !== null) studio.simulation?.run(caret.file, caret.at, value);
  };
  return (
    <View role="group" accessibilityLabel={t("Simulate result")} class="gap-2 border-t border-border pt-3">
      <View class="flex-row items-start gap-2">
        <View class="min-w-0 flex-1 gap-0.5">
          <Text class="text-note font-medium text-muted-foreground">{t("Simulate result")}</Text>
          <Text class="text-note text-pretty text-faint">{t("The stage goes on as if this had come back. Nothing is written.")}</Text>
        </View>
        <If when={props.call.returns !== null}>
          <Button size="sm" variant="ghost" onPress={() => editing.set(true)}>{t("Edit answers…")}</Button>
        </If>
      </View>
      <If when={editing()}>
        <Answers studio={studio} call={props.call} onClose={() => editing.set(false)} />
      </If>
      <View class="flex-row flex-wrap gap-1.5">
        <Each of={props.call.results} key={({ value }) => JSON.stringify(value)}>
          {(result) => {
            const chosen = () => same(result().value);
            const name = () => (result().value === null ? (result().name ?? t("It is over")) : answerTitle(props.call, result().value, studio.snapshot().collections));
            return (
              <Base
                accessibilityLabel={t("Simulate %{result}", { result: name() })}
                accessibilityState={{ selected: chosen() }}
                onPress={() => run(result().value)}
                class={`h-8 max-w-full flex-row items-center gap-1.5 rounded-(--radius-control) border px-3 ${PRESSABLE} ${chosen() ? "border-accent bg-chosen" : "border-input bg-card hover:bg-muted active:bg-press"}`}
              >
                <If when={chosen()}>
                  <Icon name="check" size="sm" class="tint-accent" />
                </If>
                <Text class="truncate text-note text-foreground">{name()}</Text>
              </Base>
            );
          }}
        </Each>
      </View>
      <If when={outcome()}>
        {(now) => (
          <View class="gap-1.5" accessibilityLiveRegion="polite">
            <If when={now().changed.length > 0} else={<Text class="text-note text-faint">{t("No variable changes up to the next line.")}</Text>}>
              <Each of={now().changed} key={({ name }) => name}>
                {(change) => (
                  <Text class="text-note text-foreground tabular-nums">
                    {t("%{name}: %{before} → %{after}", { name: change().name, before: shown(change().before), after: shown(change().after) })}
                  </Text>
                )}
              </Each>
            </If>
            <Button size="sm" variant="ghost" icon="previous" class="self-start" onPress={() => studio.simulation?.back()}>
              {t("Back to the call")}
            </Button>
          </View>
        )}
      </If>
    </View>
  );
}
