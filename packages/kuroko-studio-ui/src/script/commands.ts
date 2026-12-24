import type { DocNode } from "../native/types";
import type { Commands } from "../ui";
import { t } from "../words";
import { CARDS } from "./document";
import { isChip, type Visual } from "./visual";

const source = (node: DocNode): string => String(node.attrs?.["source"] ?? "");

/** Whether a block is a line of a condition. */
const branches = (node: DocNode): boolean => /^@(if|elif|else|endif)\b/.test(source(node));

/** Whether a condition goes with it. */
const holds = (node: DocNode): boolean => /^@(if|endif)\b/.test(source(node));

/** What can be done with the block that starts at `start`. */
export function commandsOf(visual: Visual, start: number): Commands {
  const node = visual.editor.nodeAt(start) as DocNode | null;
  if (!node) return [];
  const chip = isChip(node);
  const move = (run: () => void) => () => {
    visual.goToStart(start);
    run();
  };
  const form = CARDS.has(node.type) || node.type === "dialogue_block" || node.type === "choice_block";
  return [
    ...(form ? [{ label: t("Change it"), icon: "panel" as const, keys: "enter", run: move(() => visual.openCurrent()) }] : []),
    {
      label: t("Write below"),
      icon: "plus",
      keys: CARDS.has(node.type) ? "shift+enter" : undefined,
      run: move(() => visual.insert([{ type: "narration_block" }])),
    },
    ...(branches(node) ? [] : [{ label: t("Copy below"), icon: "layers" as const, run: () => visual.duplicate(start) }]),
    ...(branches(node) || node.type === "label_heading"
      ? []
      : [{ label: t("Only if…"), icon: "branch" as const, run: () => visual.wrap(start) }]),
    null,
    ...(chip
      ? [
          { label: t("Move left"), keys: "alt+left", run: move(() => visual.moveInRow(false)) },
          { label: t("Move right"), keys: "alt+right", run: move(() => visual.moveInRow(true)) },
        ]
      : []),
    { label: t("Move up"), keys: "alt+up", run: move(() => visual.move(false)) },
    { label: t("Move down"), keys: "alt+down", run: move(() => visual.move(true)) },
    null,
    {
      label: holds(node) ? t("Always show these lines") : t("Remove"),
      icon: "trash",
      keys: CARDS.has(node.type) ? "delete" : undefined,
      danger: !holds(node),
      run: () => visual.remove(start),
    },
  ];
}
