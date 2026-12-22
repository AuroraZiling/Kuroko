import { type JSX, Scroll, signal, View } from "nsh";

import type { LabelInfo, SceneInfo } from "../native/types";
import type { Studio } from "../studio";
import { ContextMenu, counted, Dialog, Empty, Field, Heading, IconButton, Row, TextInput } from "../ui";

const lines = (count: number) => counted(count, "line");

/** What asks for attention about a label. */
export function labelMark(label: LabelInfo): string | undefined {
  if (!label.reachable) return "nothing leads here";
  return label.dead_end ? "the story stops here" : undefined;
}

/** The scenes in the order of the story, and the parts of the one that is open. */
export function Outline(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const scenes = () => studio.snapshot().scenes;
  const making = signal(false);
  const title = signal("");
  const open = (scene: SceneInfo) => studio.scene() === scene.file;
  const problems = (scene: SceneInfo) =>
    studio.snapshot().problems.filter((problem) => problem.file === scene.file && problem.severity === "error").length;
  const here = (label: LabelInfo, scene: SceneInfo) => {
    const caret = studio.caret();
    if (caret?.file !== scene.file) return false;
    const before = scene.labels.filter(({ line }) => line <= caret.at.line);
    return before.at(-1)?.id === label.id;
  };
  return (
    <View class="flex-1">
      <Heading title={counted(scenes().length, "scene")}>
        <IconButton
          icon="plus"
          size="sm"
          label="New scene"
          onPress={() => {
            title.set("");
            making.set(true);
          }}
        />
      </Heading>
      <If when={scenes().length === 0}>
        <Empty icon="scene" title="There is no scene yet" hint="A scene is one file of the script." />
      </If>
      <Scroll class={scenes().length === 0 ? "hidden" : "flex-1"}>
        <View class="gap-px px-1.5 pb-3">
          <Each of={scenes()} key={(scene) => scene.file}>
            {(scene) => (
              <View class="gap-px">
                <ContextMenu
                  commands={[
                    { label: "Open", icon: "scene", run: () => studio.openScene(scene().file) },
                    null,
                    {
                      label: "Remove",
                      icon: "trash",
                      danger: true,
                      disabled: scene().entry,
                      run: () => studio.remove(scene().file, scene().title),
                    },
                  ]}
                >
                  <Row
                    title={scene().title}
                    detail={lines(scene().beats)}
                    icon={scene().entry ? "play" : "scene"}
                    selected={open(scene())}
                    mark={
                      problems(scene()) > 0
                        ? "error"
                        : studio.snapshot().unsaved.includes(scene().file)
                          ? "unsaved"
                          : undefined
                    }
                    markLabel={problems(scene()) > 0 ? "has problems" : "unsaved"}
                    onPress={() => studio.openScene(scene().file)}
                  />
                </ContextMenu>
                <Each of={open(scene()) ? scene().labels : []} key={(label) => label.id}>
                  {(label) => (
                    <Row
                      depth={1}
                      title={label().title ?? label().id}
                      detail={labelMark(label()) ?? lines(label().beats)}
                      icon={label().endings.length > 0 ? "flag" : "label"}
                      selected={here(label(), scene())}
                      mark={labelMark(label()) === undefined ? undefined : "warning"}
                      onPress={() => studio.go(scene().file, { line: label().line, column: 0 })}
                    />
                  )}
                </Each>
              </View>
            )}
          </Each>
        </View>
      </Scroll>
      <Dialog
        open={making()}
        title="New scene"
        action="Create"
        disabled={title().trim() === ""}
        onClose={() => making.set(false)}
        onConfirm={() => {
          making.set(false);
          studio.addScene(title().trim());
        }}
      >
        <Field label="Title">
          <TextInput label="Title" autoFocus value={title()} placeholder="The last train" onInput={title.set} />
        </Field>
      </Dialog>
    </View>
  );
}
