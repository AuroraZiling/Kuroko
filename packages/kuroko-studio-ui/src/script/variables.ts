// What a script can name: its variables and its labels.

import type { Snapshot } from "../native/types";
import type { Studio } from "../studio";
import type { Option } from "../ui";
import { t } from "../words";

/** The places a jump can go to, those of the scene at hand first. */
export function labelOptions(snapshot: Snapshot, file: string | null): Option[] {
  const here = snapshot.scenes.filter((scene) => scene.file === file);
  const elsewhere = snapshot.scenes.filter((scene) => scene.file !== file);
  return [
    ...here.flatMap((scene) => scene.labels.map((label) => ({ value: `#${label.id}`, title: label.title ?? label.id, group: t("This scene") }))),
    ...elsewhere.flatMap((scene) =>
      scene.labels.map((label) => ({ value: `${scene.id}#${label.id}`, title: label.title ?? label.id, group: scene.title })),
    ),
  ];
}

export function variableOptions(snapshot: Snapshot): Option[] {
  const { variables, persistent_variables: kept } = snapshot.manifest;
  const paths = [...Object.keys(variables), ...Object.keys(kept).map((name) => `persistent.${name}`)];
  return paths.map((path) => ({ value: path, title: path }));
}

/** A line of a scene that has to do with a variable. */
export interface Use {
  file: string;
  scene: string;
  line: number;
  words: string;
}

/** Where the scenes read or change a variable. */
export function usesOf(studio: Studio, path: string): Use[] {
  const { scenes, uses } = studio.snapshot();
  return (uses[path] ?? []).map(({ file, line }) => ({
    file,
    scene: scenes.find((scene) => scene.file === file)?.title ?? file,
    line,
    words: (studio.buffer(file)?.text().split("\n")[line] ?? "").trim(),
  }));
}
