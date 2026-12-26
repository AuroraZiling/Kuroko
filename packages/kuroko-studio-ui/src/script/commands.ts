import type { DocNode } from "../native/types";
import type { Commands } from "../ui";
import { fileOf, HEARD } from "../library/hearing";
import { t } from "../words";
import { CARDS } from "./document";
import { isChip, type Visual } from "./visual";

const source = (node: DocNode): string => String(node.attrs?.["source"] ?? "");

/** Whether a block is a line of a condition. */
const branches = (node: DocNode): boolean => /^@(if|elif|else|endif)\b/.test(source(node));

/** Whether a condition goes with it. */
const holds = (node: DocNode): boolean => /^@(if|endif)\b/.test(source(node));

/** Looks at what a card shows, or listens to what it plays; a line has its voice. */
function trying(visual: Visual, node: DocNode, start: number): Commands {
  const { studio } = visual;
  const item = visual.itemAt(start);
  if (item === null) return [];
  const card = CARDS.has(node.type);
  const file = HEARD.includes(item.kind) ? fileOf(studio, item) : null;
  const does = { keys: "alt+enter", run: () => void visual.preview(start) };
  if (file === null) return card ? [{ label: t("Preview"), icon: "eye", ...does }, null] : [];
  const heard = studio.listener.heard() === file;
  return [{ label: heard ? t("Stop") : card ? t("Listen") : t("Listen to its voice"), icon: heard ? "stop" : "play", ...does }, null];
}

/** What can be done with the block that starts at `start`. */
export function commandsOf(visual: Visual, start: number): Commands {
  const node = visual.blockAt(start);
  if (!node) return [];
  const chip = isChip(node);
  const move = (run: () => void) => () => {
    visual.goToStart(start);
    run();
  };
  const form = CARDS.has(node.type) || node.type === "dialogue_block" || node.type === "choice_block";
  return [
    ...trying(visual, node, start),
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
