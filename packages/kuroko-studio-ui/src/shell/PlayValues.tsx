import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Play } from "../stage/play";
import type { Studio } from "../studio";
import { Icon, Popover, RING, TextInput, Tooltip } from "../ui";
import { t } from "../words";
import { SetValue, show, variablesOf } from "../world/VariableForm";

/** The variables of the game that is played, to try others. It stands in the bar over the game. */
export function PlayValues(props: { studio: Studio; play: Play }): JSX.Element {
  const { studio, play } = props;
  const open = signal(false);
  const query = signal("");
  /** The one that is given another value. */
  const chosen = signal<string | null>(null);
  const all = () => variablesOf(studio.snapshot());
  const found = () => all().filter(({ path }) => path.toLowerCase().includes(query().trim().toLowerCase()));
  const now = (path: string) => play.values()[path] ?? all().find((variable) => variable.path === path)?.value ?? null;
  return (
    <If when={all().length > 0 && play.inStory()}>
      <Popover
        label={t("Values")}
        align="end"
        open={open()}
        onOpenChange={(next) => {
          open.set(next);
          chosen.set(null);
        }}
        trigger={
          <View accessibilityLabel={t("Values")} class={`size-8 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}>
            <Icon name="variable" class="tint-faint" />
            <Tooltip label={t("Values at this line")} />
          </View>
        }
      >
        <If
          when={all().find(({ path }) => path === chosen())}
          else={
            <View class="w-64 gap-2">
              <TextInput label={t("Find a variable")} icon="search" placeholder={t("Find")} value={query()} onInput={query.set} />
              <Scroll class="max-h-72">
                <Each of={found()} key={({ path }) => path}>
                  {(variable) => (
                    <Base
                      onPress={() => chosen.set(variable().path)}
                      class={`h-8 flex-row items-center gap-3 rounded-(--radius-control) px-2 hover:bg-hover active:bg-press ${RING}`}
                    >
                      <Text class="min-w-0 flex-1 truncate text-note text-popover-foreground">{variable().path}</Text>
                      <Text class="max-w-24 truncate text-note text-faint tabular-nums">{show(now(variable().path))}</Text>
                    </Base>
                  )}
                </Each>
              </Scroll>
            </View>
          }
        >
          {(variable) => (
            <SetValue
              variable={variable()}
              now={now(variable().path)}
              places={[
                {
                  label: t("Set"),
                  set: (value) => {
                    play.set(variable().path, value);
                    open.set(false);
                    chosen.set(null);
                  },
                },
              ]}
            />
          )}
        </If>
      </Popover>
    </If>
  );
}
