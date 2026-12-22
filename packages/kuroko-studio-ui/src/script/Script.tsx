import { computed, type JSX, untracked, View } from "nsh";
import type { DockAreaRef } from "nsh/base";

import { DockButton, Workbench } from "../shell/Workbench";
import { Inspector } from "../stage/Inspector";
import type { Rehearsal } from "../stage/rehearsal";
import { Stage } from "../stage/Stage";
import type { ScriptMode, Studio } from "../studio";
import { counted, Empty, Tabs } from "../ui";
import { Assets } from "./Assets";
import { Outline } from "./Outline";
import { Problems, Unresolved } from "./Problems";
import { SourceEditor } from "./SourceEditor";
import { VisualEditor } from "./VisualEditor";

/** How many scenes keep their editors, with what can be undone in them. */
const KEPT = 4;

/** Where the story is written: the scene in the middle, what it is made of around it. */
export function Script(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  let area: DockAreaRef | undefined;
  return (
    <Workbench
      name="script"
      ref={(ref) => {
        area = ref;
      }}
      panels={{
        outline: { title: "Scenes", icon: "scene", render: () => <Outline studio={studio} /> },
        assets: { title: "Assets", icon: "image", render: () => <Assets studio={studio} /> },
        scene: { title: "Script", icon: "paragraph", render: () => <Scene studio={studio} onProblems={() => area?.toggleDock("bottom")} /> },
        stage: { title: "Stage", icon: "play", render: () => <Stage studio={studio} rehearsal={rehearsal} /> },
        inspector: { title: "Details", icon: "panel", render: () => <Inspector studio={studio} /> },
        problems: { title: "Problems", icon: "warning", render: () => <Problems studio={studio} /> },
        unresolved: { title: "Unresolved assets", icon: "image", render: () => <Unresolved studio={studio} /> },
      }}
      layout={{
        left: {
          size: 250,
          layout: {
            type: "split",
            axis: "vertical",
            children: [
              { type: "tabs", panels: ["outline"] },
              { type: "tabs", panels: ["assets"] },
            ],
          },
        },
        center: { type: "tabs", panels: ["scene"] },
        right: {
          size: 480,
          layout: {
            type: "split",
            axis: "vertical",
            sizes: [348, null],
            children: [
              { type: "tabs", panels: ["stage"] },
              { type: "tabs", panels: ["inspector"] },
            ],
          },
        },
        bottom: { size: 200, open: false, layout: { type: "tabs", panels: ["problems", "unresolved"] } },
      }}
    />
  );
}

const MODES: { value: ScriptMode; label: string }[] = [
  { value: "visual", label: "Visual" },
  { value: "source", label: "Source" },
];

/** The scene that is open, in both of its editors. */
function Scene(props: { studio: Studio; onProblems: () => void }): JSX.Element {
  const { studio } = props;
  const opened = computed((before: string[] | undefined) => {
    const file = studio.scene();
    const there = new Set(studio.snapshot().scenes.map((scene) => scene.file));
    const known = (before ?? []).filter((other) => there.has(other));
    return file === null || known.includes(file) ? known : [...known.slice(1 - KEPT), file];
  });
  const errors = () => studio.snapshot().problems.filter((problem) => problem.severity === "error").length;
  return (
    <View class="flex-1">
      <View class="h-11 flex-row items-center gap-2 px-3">
        <Tabs label="Editor" items={MODES} value={studio.mode()} onChange={studio.mode.set} />
        <View class="flex-1" />
        <DockButton
          icon={errors() > 0 ? "error" : "check"}
          label={errors() > 0 ? counted(errors(), "problem") : "Problems and unresolved assets"}
          onPress={props.onProblems}
        />
      </View>
      <If when={studio.scene() === null}>
        <Empty icon="scene" title="No scene is open" hint="Make one with the plus above the scenes on the left." />
      </If>
      <Each of={opened()} key={(file) => file}>
        {(file) => <Editors studio={studio} file={file()} />}
      </Each>
    </View>
  );
}

/** Both editors of a scene stay as they are while the other is in view. */
function Editors(props: { studio: Studio; file: string }): JSX.Element {
  const { studio } = props;
  const file = untracked(() => props.file);
  const buffer = studio.buffer(file);
  if (buffer === null) return <View />;
  const open = () => studio.scene() === file && studio.workspace() === "script";
  const visual = () => open() && studio.mode() === "visual";
  const source = () => open() && studio.mode() === "source";
  const seen = computed((before: boolean | undefined) => before === true || source());
  return (
    <View class={studio.scene() === file ? "flex-1 border-t border-border" : "hidden"}>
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
