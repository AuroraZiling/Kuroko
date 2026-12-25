import { type JSX, Scroll, View } from "nsh";

import type { LabelInfo, SceneInfo } from "../native/types";
import type { Studio } from "../studio";
import { Button, ContextMenu, counted, Row, type RowSign } from "../ui";
import { t } from "../words";

const lines = (count: number) => counted(count, "line");

/** What asks for attention about a label. */
export function labelMark(label: LabelInfo): string | undefined {
  if (!label.reachable) return t("nothing leads here");
  return label.dead_end ? t("the story stops here") : undefined;
}

/** Where the line beside the parts of a scene is: under the middle of its icon. */
const RAIL = 17.5;

/** The scenes in the order of the story, and the parts of the one that is open. */
export function Outline(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const scenes = () => studio.snapshot().scenes;
  const open = (scene: SceneInfo) => studio.scene() === scene.file;
  const problems = (scene: SceneInfo) =>
    studio.snapshot().problems.filter((problem) => problem.file === scene.file && problem.severity === "error").length;
  // As the story map has them: where it starts, where it ends, what nothing leads to.
  const signs = (scene: SceneInfo): RowSign[] => [
    ...(scene.entry ? [{ icon: "play" as const, label: t("The story starts here") }] : []),
    ...(problems(scene) > 0
      ? [{ icon: "error" as const, tint: "tint-destructive", label: t("has problems") }]
      : studio.snapshot().unsaved.includes(scene.file)
        ? [{ label: t("not saved yet") }]
        : []),
  ];
  const partSigns = (label: LabelInfo): RowSign[] => [
    ...(label.endings.length > 0 ? [{ icon: "flag" as const, tint: "tint-success", label: t("Ending") }] : []),
    ...(labelMark(label) === undefined ? [] : [{ icon: "warning" as const, tint: "tint-warning", label: labelMark(label)! }]),
  ];
  const here = (label: LabelInfo, scene: SceneInfo) => {
    const caret = studio.caret();
    if (caret?.file !== scene.file) return false;
    const before = scene.labels.filter(({ line }) => line <= caret.at.line);
    return before.at(-1)?.id === label.id;
  };
  return (
    <View class="flex-1">
      <Scroll class="flex-1">
        <View class="gap-0.5 px-2 pb-3">
          <Each of={scenes()} key={(scene) => scene.file}>
            {(scene) => (
              <View class="gap-0.5">
                <ContextMenu
                  commands={[
                    { label: t("Open"), icon: "scene", run: () => studio.openScene(scene().file) },
                    null,
                    {
                      label: t("Remove"),
                      icon: "trash",
                      danger: true,
                      disabled: scene().entry,
                      run: () => studio.remove(scene().file, scene().title),
                    },
                  ]}
                >
                  <Row
                    rank="title"
                    title={scene().title}
                    detail={`${scene().beats}`}
                    detailLabel={lines(scene().beats)}
                    icon="scene"
                    open={open(scene())}
                    selected={open(scene()) && !scene().labels.some((label) => here(label, scene()))}
                    signs={signs(scene())}
                    onPress={() => studio.openScene(scene().file)}
                  />
                </ContextMenu>
                <If when={open(scene()) && scene().labels.length > 0}>
                  <View class="gap-px pb-2">
                    {/* What hangs on it is all of the scene. */}
                    <View class="pointer-events-none absolute top-0 bottom-3 w-px bg-input" style={{ left: RAIL }} />
                    <Each of={scene().labels} key={(label) => label.id}>
                      {(label) => (
                        <Row
                          rank="part"
                          title={label().title ?? label().id}
                          detail={`${label().beats}`}
                          detailLabel={lines(label().beats)}
                          cue={here(label(), scene())}
                          selected={here(label(), scene())}
                          signs={partSigns(label())}
                          onPress={() => studio.go(scene().file, { line: label().line, column: 0 })}
                        />
                      )}
                    </Each>
                  </View>
                </If>
              </View>
            )}
          </Each>
          <Button size="sm" variant="ghost" icon="plus" class="mt-1 self-start" onPress={() => studio.making.set("scene")}>{t("New scene")}</Button>
        </View>
      </Scroll>
    </View>
  );
}
