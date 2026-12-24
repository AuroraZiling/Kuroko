import { cleanup, ErrorBoundary, Loading, mount, resource, signal, Text, View } from "nsh";
import { Application, Window } from "nsh/desktop";
import { t } from "nsh/i18n";

import { openGame } from "./src/boot";
import { follow } from "./src/follow";
import type { Player } from "./src/player";
import { PlayerView } from "./src/PlayerView";
import { checkForUpdates } from "./src/updates";

const title = signal("Kuroko");
const opened = signal(false);

let player: Player | null = null;
// The window is gone by then, and all that listened in it.
Application.on("quit", () => player?.leave());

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


function Play(props: { player: Player }) {
  cleanup(() => props.player.dispose());

  follow(() => props.player.game().title, title.set);
  return <PlayerView player={props.player} ownWindow />;
}

function App() {
  const game = resource(async () => {
    player = await openGame();
    title.set(player.game().title);
    opened.set(true);
    void checkForUpdates(player, true);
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
