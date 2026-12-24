import { type JSX, Scroll, View } from "nsh";

import type { LabelInfo, SceneInfo } from "../native/types";
import { ListHeading } from "../shell/ListHeading";
import type { Studio } from "../studio";
import { ContextMenu, counted, IconButton, Row } from "../ui";
import { t } from "../words";

const lines = (count: number) => counted(count, "line");

/** What asks for attention about a label. */
export function labelMark(label: LabelInfo): string | undefined {
  if (!label.reachable) return t("nothing leads here");
  return label.dead_end ? t("the story stops here") : undefined;
}

/** The scenes in the order of the story, and the parts of the one that is open. */
export function Outline(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const scenes = () => studio.snapshot().scenes;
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
      <ListHeading studio={studio} title={t("Scenes")} count={scenes().length}>
        <IconButton icon="plus" size="sm" label={t("New scene")} onPress={() => studio.making.set("scene")} />
      </ListHeading>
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
                    title={scene().title}
                    detail={`${scene().beats}`}
                    detailLabel={lines(scene().beats)}
                    icon={scene().entry ? "play" : "scene"}
                    selected={open(scene()) && !scene().labels.some((label) => here(label, scene()))}
                    mark={
                      problems(scene()) > 0
                        ? "error"
                        : studio.snapshot().unsaved.includes(scene().file)
                          ? "unsaved"
                          : undefined
                    }
                    markLabel={problems(scene()) > 0 ? t("has problems") : t("not saved yet")}
                    onPress={() => studio.openScene(scene().file)}
                  />
                </ContextMenu>
                <Each of={open(scene()) ? scene().labels : []} key={(label) => label.id}>
                  {(label) => (
                    <Row
                      depth={1}
                      title={label().title ?? label().id}
                      detail={`${label().beats}`}
                      detailLabel={[lines(label().beats), labelMark(label())].filter(Boolean).join(", ")}
                      icon={label().endings.length > 0 ? "flag" : "label"}
                      selected={here(label(), scene())}
                      mark={labelMark(label()) === undefined ? undefined : "warning"}
                      hint={labelMark(label())}
                      onPress={() => studio.go(scene().file, { line: label().line, column: 0 })}
                    />
                  )}
                </Each>
              </View>
            )}
          </Each>
        </View>
      </Scroll>
    </View>
  );
}
