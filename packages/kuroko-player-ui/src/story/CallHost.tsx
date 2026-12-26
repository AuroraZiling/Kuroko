import { ErrorBoundary, type JSX, Text, View } from "nsh";
import { t } from "nsh/i18n";

import { access } from "../parts";
import type { Player } from "../player";
import type { CallProps, Collections } from "../runtime/game-ui";
import type { CallBeat, Json } from "../runtime/protocol";
import { Button, Layer, Presence } from "../ui";

/** Shows the screen of an `@call ui:Name`, and takes what it returns back to the story. */
export function CallHost(props: { player: Player }) {
  const { player } = props;
  const call = () => {
    const beat = player.view()?.beat;
    return beat?.type === "call" && beat.kind === "ui" && !player.staging() ? beat : null;
  };
  const screen = (beat: CallBeat): JSX.Element => {
    const Screen = player.custom.screens.get(beat.target);
    if (Screen === undefined) return <Missing player={player} call={beat} />;
    // Only the first answer counts, and only while the story waits for it.
    const complete = (value?: Json) => {
      if (call() === beat) player.complete(beat.id, value);
    };
    // What is in them was checked against what the call declares.
    const records = ((collection: keyof Collections) => player.records(collection)) as unknown as CallProps["records"];
    return (
      <ErrorBoundary fallback={(error) => <Missing player={player} call={beat} error={error} />}>
        <Screen
          args={beat.args}
          variables={player.variables()}
          language={player.game().language}
          asset={(kind, key) => player.asset(kind, key)}
          records={records}
          record={(collection, id) => records(collection).find((record) => (record as { id: string }).id === id) ?? null}
          complete={complete}
          {...access(player)}
        />
      </ErrorBoundary>
    );
  };
  return (
    <Presence when={call() !== null} class="absolute inset-0 bg-scrim">
      <Each of={call() ? [call()!] : []} key={(beat) => beat}>
        {(beat) => (
          <View class="flex-1 items-center justify-center p-6">
            <Layer open={() => call() === beat()}>
              <Presence when motion="rise">{screen(beat())}</Presence>
            </Layer>
          </View>
        )}
      </Each>
    </Presence>
  );
}

/** A storyboard of the screen: what was asked, and what goes on instead. */
function Missing(props: { player: Player; call: CallBeat; error?: unknown }) {
  const { player, call } = props;
  const mock = player.mockReturn(call.target);
  const args = Object.entries(call.args);
  return (
    <View class="w-120 gap-5 rounded-(--radius-lg) border border-border bg-card p-6 shadow-xl">
      <View class="gap-1">
        <Text class="text-xl font-semibold text-card-foreground">{call.target}</Text>
        <Text class="text-base leading-6 text-muted-foreground">
          {props.error === undefined
            ? t(player.custom.elsewhere ? "call.elsewhere" : "call.missing")
            : t("call.failed", { reason: props.error instanceof Error ? props.error.message : String(props.error) })}
        </Text>
      </View>
      <View class="gap-2 rounded-(--radius) bg-muted p-4">
        <Each of={args} key={([name]) => name}>
          {(arg) => <Text class="text-sm text-foreground">{`${arg()[0]} = ${JSON.stringify(arg()[1])}`}</Text>}
        </Each>
        <Text class="text-sm font-medium text-foreground">{t("call.returns", { value: JSON.stringify(mock ?? null) })}</Text>
      </View>
      <Button variant="primary" class="self-end" onPress={() => player.complete(call.id, mock)}>
        {t("call.continue")}
      </Button>
    </View>
  );
}
