// The app `stage.test.tsx` opens: both renderers of the stage, side by side, at the same snapshots of `host.params`.
// Views draw the left one and the graphics card the right one. Only the right one moves: a test waits for views to stand
// still.

import { host, mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Window } from "nsh/desktop";

import "kuroko/runtime";

import { type Player, type StageExtras, StageRenderer, type StageState, StageView } from "../src/index";
import body from "./stage/body.png?url";
import doll from "./stage/doll.inp?url";
import face from "./stage/face.png?url";
import night from "./stage/night.png?url";
import sea from "./stage/sea.png?url";
import wipe from "./stage/wipe.png?url";

const { root, states, extras, width, height } = host.params as unknown as {
  root: string;
  states: StageState[];
  extras: StageExtras;
  width: number;
  height: number;
};
const at = signal(0);

/** A page may not read the files of the computer it is on, whatever system a test calls it. */
const page = "document" in globalThis;
const held = new Map<string, string>();
if (page) {
  const hold = async ([name, file]: [string, string]) => {
    // What a file is, is known by the end of its address.
    held.set(name, `${URL.createObjectURL(await (await fetch(file)).blob())}#${name}`);
  };
  await Promise.all(Object.entries({ "body.png": body, "doll.inp": doll, "face.png": face, "night.png": night, "sea.png": sea, "wipe.png": wipe }).map(hold));
}
const url = (path: string) => held.get(path) ?? root + path;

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
      <View class="flex-row">
        <Button accessibilityLabel="Next" class="h-10 w-20" onPress={() => at.update((now) => now + 1)}>
          <Text class="text-stage-foreground">{`Stage ${at() + 1}`}</Text>
        </Button>
        {page ? <Text class="text-stage-foreground">In a page</Text> : null}
      </View>
    </View>
  </Window>
));
