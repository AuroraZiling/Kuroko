import { computed, type JSX, Text, untracked, View } from "nsh";

import { toggleFocus } from "../arrangement";
import { ArrangeMenu } from "../shell/ArrangeMenu";
import { StageSwitch } from "../shell/StageSwitch";
import type { Rehearsal } from "../stage/rehearsal";
import type { ScriptMode, Studio } from "../studio";
import { Button, type Commands, Empty, Icon, Menu, RING, Tabs } from "../ui";
import { t, told, w } from "../words";
import { FirstSteps } from "./FirstSteps";
import { Beside } from "./Reference";
import { SourceEditor } from "./SourceEditor";
import { VisualEditor } from "./VisualEditor";

/** How many scenes keep their editors, with what can be undone in them. */
const KEPT = 4;

const MODES: { value: ScriptMode; label: string }[] = [
  { value: "visual", label: w("Visual") },
  { value: "source", label: w("Source") },
];

/** Where the story is written: the scene that is open, in both of its editors. */
export function Script(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const opened = computed((before: string[] | undefined) => {
    const file = studio.scene();
    const there = new Set(studio.snapshot().scenes.map((scene) => scene.file));
    const known = (before ?? []).filter((other) => there.has(other));
    return file === null || known.includes(file) ? known : [...known.slice(1 - KEPT), file];
  });
  return (
    <View class="flex-1">
      <View class={studio.scene() === null ? "hidden" : "h-11 flex-row items-center gap-2 pr-2 pl-2"}>
        <View class="flex-1 flex-row">
          <ScenePicker studio={studio} />
        </View>
        <Tabs size="sm" label={t("Editor")} items={told(MODES)} value={studio.mode()} onChange={studio.mode.set} />
        <If when={studio.alone()}>
          <Button size="sm" variant="ghost" icon="shrink" hint={t("What was beside the page is as it was")} keys="mod+shift+f" onPress={() => toggleFocus(studio)}>{t("Show the panes")}</Button>
        </If>
        <View class="flex-row">
          <ArrangeMenu studio={studio} />
          <StageSwitch studio={studio} />
        </View>
      </View>
      <FirstSteps studio={studio} rehearsal={rehearsal} />
      <If when={studio.scene() === null}>
        <Empty icon="scene" title={t("Write the first scene")} hint={t("A scene is one file of the script: who is there, what they say and what is seen.")}>
          <Button variant="primary" icon="plus" onPress={() => studio.making.set("scene")}>{t("New scene")}</Button>
        </Empty>
      </If>
      <View class={studio.scene() === null ? "hidden" : "@container flex-1"}>
        <View class="flex-1 flex-col-reverse @min-[900px]:flex-row">
          <View class="min-h-0 min-w-0 flex-1">
            <Each of={opened()} key={(file) => file}>
              {(file) => <Editors studio={studio} file={file()} />}
            </Each>
          </View>
          <Beside studio={studio} />
        </View>
      </View>
    </View>
  );
}

/** Which scene is open, and the way to the others while the drawer is closed. */
function ScenePicker(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const title = () => studio.sceneInfo()?.title ?? "";
  const commands = (): Commands => [
    ...studio.snapshot().scenes.map((scene) => ({
      label: scene.title,
      checked: scene.file === studio.scene(),
      run: () => studio.openScene(scene.file),
    })),
    null,
    { label: t("New scene…"), icon: "plus", run: () => studio.making.set("scene") },
  ];
  return (
    <Menu
      commands={commands()}
      trigger={
        <View
          accessibilityLabel={t("Scene: %{title}. Open another", { title: title() })}
          class={`h-8 shrink flex-row items-center gap-1.5 rounded-(--radius-control) px-2.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <Text class="truncate shrink text-body font-semibold text-foreground">{title()}</Text>
          <Icon name="chevronDown" size="sm" class="tint-faint" />
        </View>
      }
    />
  );
}

/** Both editors of a scene stay as they are while the other is in view. */
function Editors(props: { studio: Studio; file: string }): JSX.Element {
  const { studio } = props;
  const file = untracked(() => props.file);
  const buffer = studio.buffer(file);
  if (buffer === null) return <View />;
  const open = () => studio.scene() === file && studio.scripting();
  const visual = () => open() && studio.mode() === "visual";
  const source = () => open() && studio.mode() === "source";
  const seen = computed((before: boolean | undefined) => before === true || source());
  return (
    <View class={studio.scene() === file ? "flex-1" : "hidden"}>
      <View class={studio.mode() === "visual" ? "flex-1" : "hidden"}>
        <VisualEditor studio={studio} buffer={buffer} shown={visual} />
      </View>
      <If when={seen()}>
        <View class={studio.mode() === "source" ? "flex-1" : "hidden"}>
          <SourceEditor studio={studio} buffer={buffer} shown={source} />
        </View>
      </If>
    </View>
  );
}
