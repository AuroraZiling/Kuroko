// The app `stage.test.tsx` opens: both renderers of the stage, side by side, at the same snapshots of `host.params`.
// Views draw the left one and the graphics card the right one. Only the right one moves: a test waits for views to stand
// still.

import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Window } from "nsh/desktop";

import "kuroko/runtime";

import { type Player, type StageExtras, StageRenderer, type StageState, StageView } from "../src/index";

const { root, states, extras, width, height } = host.params as unknown as {
  root: string;
  states: StageState[];
  extras: StageExtras;
  width: number;
  height: number;
};
const at = signal(0);
const url = (path: string) => root + path;

/** What a stage asks of a player. */
const player = {
  url,
  file: url,
  stage: () => states[at()]!,
  game: () => ({ stage: states[at()]!.snapshot, ...extras }),
  speech: () => ({ mouths: {}, talking: null }),
  loadWith() {},
} as unknown as Player;

mount(() => (
  <Window id="main" defaultSize={{ width: width * 2, height: height + 40 }}>
    <View class="flex-1 bg-stage">
      <View class="flex-row">
        <View class="overflow-hidden" style={{ width, height }}>
          <StageRenderer state={{ ...states[at()]!, instant: true }} url={url} width={width} height={height} extras={extras} paused />
        </View>
        <View class="overflow-hidden" style={{ width, height }}>
          <StageView player={player} width={width} height={height} paused />
        </View>
      </View>
      <Button accessibilityLabel="Next" class="h-10 w-20" onPress={() => at.update((now) => now + 1)}>
        <Text class="text-stage-foreground">{`Stage ${at() + 1}`}</Text>
      </Button>
    </View>
  </Window>
));
