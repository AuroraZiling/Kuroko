import { cleanup, computed, effect, type JSX, keymap, signal, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Flow } from "../native/types";
import type { Studio } from "../studio";
import { counted, Empty, IconButton, RING, say } from "../ui";
import { Graph, type GraphRef, missingFrom, partMark } from "./Graph";

const NEARER = 1.25;

/** The whole story as a map: where it starts, branches and ends, and what is in the way. */
export function Board(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const shown = () => studio.workspace() === "board";
  // It is laid out only for somebody who looks at it.
  let last: Flow | undefined;
  const flow = computed((): Flow => {
    const looking = shown();
    if (looking || last === undefined) last = studio.flow();
    return last;
  });
  const graph = signal<GraphRef | null>(null);
  const endings = () => new Set(flow().parts.flatMap((part) => part.endings)).size;
  const odd = () =>
    flow().parts.filter((part, index) => ["bad", "odd"].includes(partMark(part, missingFrom(flow(), index))?.tone ?? ""));
  let looked = -1;
  const lookOn = () => {
    looked = (looked + 1) % odd().length;
    graph()?.choose(odd()[looked]!.id);
  };
  const arranged = () => Object.keys(flow().moved).length > 0;
  const arrange = () => {
    const { moved } = flow();
    studio.arrange({});
    say({ title: "The storyboard is arranged again", action: { label: "Put it back", run: () => studio.arrange(moved) } });
  };
  const nearer = () => graph()?.zoomBy(NEARER);
  const farther = () => graph()?.zoomBy(1 / NEARER);
  const fit = () => graph()?.fit();
  effect(() => {
    if (!shown()) return;
    cleanup(keymap.bind({ plus: nearer, "=": nearer, "-": farther, "0": fit }, { scope: "window", when: "notEditing" }));
  });
  return (
    <View class="flex-1 bg-panel">
      <If when={flow().parts.length > 0} else={<Empty icon="board" title="There is no scene yet" hint="Scenes made in the script show up here." />}>
        <View class="h-11 flex-row items-center gap-4 border-b border-border pr-2 pl-6">
          <Text role="header" class="text-sm font-semibold text-foreground">{counted(flow().parts.length, "part")}</Text>
          <Text class="text-xs text-muted-foreground">{counted(new Set(flow().parts.map((part) => part.file)).size, "scene")}</Text>
          <Text class="text-xs text-muted-foreground">{counted(endings(), "ending")}</Text>
          <If when={odd().length > 0}>
            <Base
              accessibilityHint="Goes from one to the next"
              onPress={lookOn}
              class={`h-7 flex-row items-center gap-1.5 rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
            >
              <View class="size-1.5 rounded-full bg-warning" />
              <Text class="text-xs text-warning">{`${counted(odd().length, "part")} to look at`}</Text>
            </Base>
          </If>
          <View class="flex-1" />
          <View role="toolbar" accessibilityLabel="Storyboard" class="flex-row items-center gap-0.5">
            <IconButton icon="arrange" size="sm" label="Arrange again" disabled={!arranged()} onPress={arrange} />
            <IconButton icon="fit" size="sm" label="Show the whole story" keys="0" onPress={fit} />
            <IconButton icon="minus" size="sm" label="Zoom out" keys="-" onPress={farther} />
            <Text class="w-10 text-center text-xs text-muted-foreground tabular-nums">{`${Math.round((graph()?.level() ?? 1) * 100)}%`}</Text>
            <IconButton icon="plus" size="sm" label="Zoom in" keys="plus" onPress={nearer} />
          </View>
        </View>
        <Graph studio={studio} flow={flow()} shown={shown()} ref={graph.set} />
      </If>
    </View>
  );
}
