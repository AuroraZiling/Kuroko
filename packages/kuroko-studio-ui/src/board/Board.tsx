import { cleanup, computed, effect, type InputRef, type JSX, keymap, signal, Text, View } from "nsh";
import { follow } from "kuroko-player-ui";

import type { Flow } from "../native/types";
import type { Caret, Studio } from "../studio";
import { Button, Empty, IconButton, say } from "../ui";
import { t } from "../words";
import { Finder } from "./Finder";
import { foundIn, type Kind } from "./finding";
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
  const { memory } = studio;
  const was = memory.recall<{ folded: string[]; kind: Kind; query: string }>("map");
  /** The files of the scenes that are one card each. */
  const folded = signal<ReadonlySet<string>>(new Set(was?.folded));
  // It is laid out only for somebody who looks at it.
  let last: Flow | undefined;
  const flow = computed((): Flow => {
    const looking = shown();
    if (looking || last === undefined) last = studio.flow([...folded()]);
    return last;
  });
  const graph = signal<GraphRef | null>(null);
  const files = () => new Set(flow().parts.map((part) => part.file));
  const allFolded = () => flow().parts.every((part) => part.folds > 0);
  const fold = (file: string) => {
    folded.update((files) => new Set(files.has(file) ? [...files].filter((other) => other !== file) : [...files, file]));
    // What it stands for now is where the writer was.
    const part = flow().parts.find((part) => part.file === file);
    if (part) queueMicrotask(() => graph()?.go(part.id));
  };
  const foldAll = () => {
    folded.set(allFolded() ? new Set() : files());
    queueMicrotask(() => graph()?.fit());
  };

  // What is looked for. The map goes there, and the caret of the script stays where it is.
  let field: InputRef | undefined;
  const kind = signal<Kind>(was?.kind ?? "all");
  const query = signal(was?.query ?? "");
  const kept = () => ({ folded: [...folded()], kind: kind(), query: query() });
  cleanup(memory.attend("map", kept));
  follow(() => JSON.stringify(kept()), () => memory.touch());
  const at = signal<string | null>(null);
  const found = computed(() => foundIn(flow(), kind(), query()));
  const place = () => {
    const index = found()?.indexOf(at() ?? "") ?? -1;
    return index < 0 ? null : index;
  };
  const step = (by: number) => {
    const all = found() ?? [];
    if (all.length === 0) return;
    const now = place();
    const next = all[now === null ? (by > 0 ? 0 : all.length - 1) : (now + by + all.length) % all.length]!;
    at.set(next);
    graph()?.go(next);
  };
  follow(
    () => `${kind()} ${query()}`,
    () => {
      at.set(null);
      graph()?.reveal(found() ?? []);
    },
  );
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
    const keys = { plus: nearer, "=": nearer, "-": farther, "0": fit, c: () => graph()?.center() };
    cleanup(keymap.bind(keys, { scope: "window", when: "notEditing" }));
    cleanup(keymap.bind({ "mod+f": () => field?.focus() }, { scope: "window" }));
  });
  return (
    <View class="flex-1 bg-panel">
      <If when={flow().parts.length > 0} else={<None studio={studio} />}>
        <Graph
          studio={studio}
          flow={flow()}
          shown={shown()}
          found={found() === null ? null : new Set(found())}
          onFold={fold}
          onPlay={props.onPlay}
          ref={graph.set}
        />
        <View class={`${FLOAT} top-3 left-3 h-11 px-1.5`}>
          <Finder
            flow={flow()}
            kind={kind()}
            query={query()}
            found={found()?.length ?? null}
            at={place()}
            onKind={kind.set}
            onQuery={query.set}
            onStep={step}
            ref={(ref) => {
              field = ref;
            }}
          />
        </View>
        <View class={`${FLOAT} right-3 bottom-3 h-10 gap-0.5 px-1`} role="toolbar" accessibilityLabel={t("Story Map")}>
          <IconButton icon="minus" label={t("Zoom out")} keys="-" placement="top" onPress={farther} />
          <Text class="w-12 text-center text-note text-muted-foreground tabular-nums">{`${Math.round((graph()?.level() ?? 1) * 100)}%`}</Text>
          <IconButton icon="plus" label={t("Zoom in")} keys="plus" placement="top" onPress={nearer} />
          <View class="mx-1 h-4 w-px bg-border" />
          <IconButton icon="fit" label={t("Show the whole story")} keys="0" placement="top" onPress={fit} />
          <IconButton icon="locate" label={t("Show where the caret is")} keys="c" placement="top" onPress={() => graph()?.center()} />
          <IconButton
            icon="layers"
            label={allFolded() ? t("Show every part") : t("Show each scene as one card")}
            placement="top"
            pressed={allFolded()}
            onPress={foldAll}
          />
          <IconButton icon="arrange" label={t("Arrange again")} placement="top" disabled={!arranged()} onPress={arrange} />
        </View>
      </If>
    </View>
  );
}
