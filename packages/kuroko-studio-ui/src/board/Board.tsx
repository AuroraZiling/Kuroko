import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { LabelInfo, SceneInfo } from "../native/types";
import { labelMark } from "../script/Outline";
import type { Studio } from "../studio";
import { counted, Empty, Icon, RING } from "../ui";

/** Every scene with its parts side by side: where the story ends, and what nothing leads to. */
export function Board(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const scenes = () => studio.snapshot().scenes;
  const labels = () => scenes().flatMap((scene) => scene.labels);
  const endings = () => new Set(labels().flatMap((label) => label.endings)).size;
  const loose = () => labels().filter((label) => labelMark(label) !== undefined).length;
  return (
    <View class="flex-1 bg-panel">
      <If when={scenes().length > 0} else={<Empty icon="board" title="There is no scene yet" hint="Scenes made in the script show up here." />}>
        <View class="h-11 flex-row items-center gap-4 border-b border-border px-6">
          <Text role="header" class="text-sm font-semibold text-foreground">{counted(scenes().length, "scene")}</Text>
          <Text class="text-xs text-muted-foreground">{counted(labels().length, "part")}</Text>
          <Text class="text-xs text-muted-foreground">{counted(endings(), "ending")}</Text>
          <If when={loose() > 0}>
            <View class="flex-row items-center gap-1.5">
              <View class="size-1.5 rounded-full bg-warning" />
              <Text class="text-xs text-warning">{`${counted(loose(), "part")} to look at`}</Text>
            </View>
          </If>
        </View>
        <Scroll class="flex-1">
          <View class="flex-row flex-wrap items-start gap-5 p-6">
            <Each of={scenes()} key={(scene) => scene.file}>
              {(scene) => <Scene studio={studio} scene={scene()} />}
            </Each>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function Scene(props: { studio: Studio; scene: SceneInfo }): JSX.Element {
  const { studio } = props;
  return (
    <View class="w-72 gap-1.5 rounded-(--radius-card) border border-border bg-background/60 p-2">
      <Base
        accessibilityLabel={`${props.scene.title}, open the scene`}
        onPress={() => studio.go(props.scene.file)}
        class={`flex-row items-center gap-2 rounded-(--radius-control) px-2 py-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
      >
        <Icon name={props.scene.entry ? "play" : "scene"} size="sm" class={props.scene.entry ? "tint-accent" : "tint-faint"} />
        <Text class="truncate flex-1 text-sm font-semibold text-foreground">{props.scene.title}</Text>
        <Text class="text-xs text-faint tabular-nums">{counted(props.scene.beats, "line")}</Text>
      </Base>
      <Each of={props.scene.labels} key={(label) => label.id}>
        {(label) => <Part studio={studio} file={props.scene.file} label={label()} />}
      </Each>
    </View>
  );
}

function Part(props: { studio: Studio; file: string; label: LabelInfo }): JSX.Element {
  const mark = () => labelMark(props.label);
  return (
    <Base
      accessibilityLabel={[props.label.title ?? props.label.id, ...props.label.endings.map((ending) => `ending ${ending}`), mark()]
        .filter(Boolean)
        .join(", ")}
      onPress={() => props.studio.go(props.file, { line: props.label.line, column: 0 })}
      class={`gap-1 rounded-(--radius-control) border bg-card px-3 py-2 transition-colors duration-120 hover:bg-muted active:bg-press ${mark() === undefined ? "border-border" : "border-warning/60"} ${RING}`}
    >
      <View class="flex-row items-center gap-2">
        <Text class="truncate flex-1 text-sm text-foreground">{props.label.title ?? props.label.id}</Text>
        <Text class="text-xs text-faint tabular-nums">{counted(props.label.beats, "line")}</Text>
      </View>
      <Each of={props.label.endings} key={(ending) => ending}>
        {(ending) => (
          <View class="flex-row items-center gap-1.5">
            <Icon name="flag" size="sm" class="tint-success" />
            <Text class="truncate text-xs text-muted-foreground">{ending()}</Text>
          </View>
        )}
      </Each>
      <If when={mark()}>{(words) => <Text class="text-xs text-warning">{words()}</Text>}</If>
    </Base>
  );
}
