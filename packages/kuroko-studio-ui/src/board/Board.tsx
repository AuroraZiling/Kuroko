import { cleanup, computed, effect, type JSX, keymap, signal, Text, View } from "nsh";

import type { Flow } from "../native/types";
import type { Caret, Studio } from "../studio";
import { Button, counted, Empty, IconButton, say } from "../ui";
import { t } from "../words";
import { Graph, type GraphRef } from "./Graph";

const NEARER = 1.25;

/** What lies over the canvas: as little of it as it needs. */
const FLOAT = "absolute flex-row items-center rounded-(--radius-popup) border border-border bg-popover shadow-md";

function None(props: { studio: Studio }): JSX.Element {
  return (
    <Empty icon="board" title={t("The story starts with a scene")} hint={t("Every scene stands here, with the ways between them.")}>
      <Button variant="primary" icon="plus" onPress={() => props.studio.making.set("scene")}>{t("New scene")}</Button>
    </Empty>
  );
}

/** The whole story as a map: where it starts, branches and ends, and what is in the way. */
export function Board(props: { studio: Studio; onPlay: (from: Caret) => void }): JSX.Element {
  const { studio } = props;
  const shown = () => studio.view() === "map";
  // It is laid out only for somebody who looks at it.
  let last: Flow | undefined;
  const flow = computed((): Flow => {
    const looking = shown();
    if (looking || last === undefined) last = studio.flow();
    return last;
  });
  const graph = signal<GraphRef | null>(null);
  const scenes = () => new Set(flow().parts.map((part) => part.file)).size;
  const endings = () => new Set(flow().parts.flatMap((part) => part.endings)).size;
  const arranged = () => Object.keys(flow().moved).length > 0;
  const arrange = () => {
    const { moved } = flow();
    studio.arrange({});
    say({ title: t("The story map is arranged again"), action: { label: t("Put it back"), run: () => studio.arrange(moved) } });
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
      <If when={flow().parts.length > 0} else={<None studio={studio} />}>
        <Graph studio={studio} flow={flow()} shown={shown()} onPlay={props.onPlay} ref={graph.set} />
        <View class={`${FLOAT} pointer-events-none top-3 left-3 h-9 gap-3 px-3.5`} role="group" accessibilityLabel={t("The story in numbers")}>
          <Text class="text-note font-medium text-foreground tabular-nums">{counted(flow().parts.length, "part")}</Text>
          <Text class="text-note text-muted-foreground tabular-nums">{counted(scenes(), "scene")}</Text>
          <Text class="text-note text-muted-foreground tabular-nums">{counted(endings(), "ending")}</Text>
        </View>
        <View class={`${FLOAT} right-3 bottom-3 h-10 gap-0.5 px-1`} role="toolbar" accessibilityLabel={t("Story Map")}>
          <IconButton icon="minus" label={t("Zoom out")} keys="-" placement="top" onPress={farther} />
          <Text class="w-12 text-center text-note text-muted-foreground tabular-nums">{`${Math.round((graph()?.level() ?? 1) * 100)}%`}</Text>
          <IconButton icon="plus" label={t("Zoom in")} keys="plus" placement="top" onPress={nearer} />
          <View class="mx-1 h-4 w-px bg-border" />
          <IconButton icon="fit" label={t("Show the whole story")} keys="0" placement="top" onPress={fit} />
          <IconButton icon="arrange" label={t("Arrange again")} placement="top" disabled={!arranged()} onPress={arrange} />
        </View>
      </If>
    </View>
  );
}
