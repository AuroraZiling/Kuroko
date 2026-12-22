import { cleanup, ErrorBoundary, Loading, mount, platform, resource, signal, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { t } from "nsh/i18n";

import { openGame } from "./src/boot";
import { follow } from "./src/follow";
import type { Player } from "./src/player";
import { PlayerView } from "./src/PlayerView";

const title = signal("Kuroko");
const opened = signal(false);

function Problem(props: { error: unknown }) {
  return (
    <View class="flex-1 items-center justify-center gap-2 bg-stage p-8">
      <Text class="text-xl font-semibold text-stage-foreground">{opened() ? t("problem.playing") : t("problem.opening")}</Text>
      <Text class="select-text text-center text-base text-stage-foreground/70">
        {props.error instanceof Error ? props.error.message : String(props.error)}
      </Text>
    </View>
  );
}

/** Elsewhere a `<Window>` is only the app's one surface, which nothing can put into full screen. */
const HAS_WINDOW = ["windows", "macos", "linux"].includes(platform.os);

function Play(props: { player: Player }) {
  cleanup(() => props.player.dispose());
  follow(() => props.player.game().title, title.set);
  return <PlayerView player={props.player} ownWindow={HAS_WINDOW} />;
}

function App() {
  const game = resource(async () => {
    const player = await openGame();
    title.set(player.game().title);
    opened.set(true);
    return player;
  });
  return (
    <ErrorBoundary fallback={(error) => <Problem error={error} />}>
      <Loading fallback={<View class="flex-1 bg-stage" />}>
        <If when={game()}>{(player) => <Play player={player()} />}</If>
      </Loading>
    </ErrorBoundary>
  );
}

mount(() => (
  <Window id="main" title={title()} defaultSize={{ width: 1280, height: 720 }} minSize={{ width: 640, height: 360 }} restoreBounds>
    <App />
  </Window>
));
