import type { CharacterCard, DocNode } from "../native/types";
import { spaced } from "../library/items";
import type { Command, Commands } from "../ui";
import { fileOf, HEARD } from "../library/hearing";
import { t } from "../words";
import { CARDS } from "./document";
import { characterOf } from "./glance";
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

/** The same for the line that starts at `start`, wherever the caret is. */
function atLine(visual: Visual, start: number): Commands {
  // The line is where the caret goes first.
  const there = (commands: Commands): Commands =>
    commands.map((command) =>
      command === null || "caption" in command
        ? command
        : { ...command, ...(command.commands ? { commands: there(command.commands) } : { run: () => (visual.attend(start), command.run?.()) }) },
    );
  const { recorded, name } = { recorded: visual.current().start === start ? visual.recorded() : null, name: speakerOf(visual.blockAt(start)!) };
  const known = recorded === null ? null : visual.studio.references.of(recorded);
  const what = known?.person?.name ?? known?.page?.title ?? name;
  const looks: Commands = recorded === null || what === "" ? [] : [{ label: t("Look up %{name}", { name: what }), icon: "book", keys: "mod+shift+i", run: () => void visual.lookUp() }];
  return [...looks, ...there(saying(visual, visual.indexAt(start)))];
}

const isLine = ({ type }: DocNode): boolean => type === "narration_block" || type === "dialogue_block";
const speakerOf = (node: DocNode): string => String(node.content?.find(({ type }) => type === "speaker")?.attrs?.["speaker"] ?? "");

/** Who says the lines that are selected, and how they look while they do. */
function saying(visual: Visual, only: number | null = null): Commands {
  const { studio } = visual;
  const { from, blocks } = only === null ? visual.lines() : { from: only, blocks: visual.blocks().slice(only, only + 1) };
  const lines = blocks.filter(isLine);
  const cast = visual.likely(from);
  if (lines.length === 0 || cast.length === 0) return [];
  const said = lines.map((line) => characterOf(studio, speakerOf(line)));
  const says = (who: CharacterCard | undefined) => said.every((one) => one === who);
  const nobody = lines.every(({ type }) => type === "narration_block");
  const speakers = [...new Set(said)].filter((who) => who !== undefined);
  const looks = [...new Set(speakers.flatMap(({ expressions }) => Object.keys(expressions)))];
  const now = new Set(lines.map((line) => line.content?.[0]?.attrs?.["expression"] ?? null));
  const by: Command = {
    label: t("Said by"),
    icon: "person",
    commands: [
      ...cast.map((who) => ({ label: who.name, checked: says(who), run: () => visual.sayAll(who.name) })),
      null,
      { label: t("Nobody: it is told"), checked: nobody, run: () => visual.sayAll(null) },
    ],
  };
  const how: Command = {
    label: t("Expression"),
    icon: "image",
    commands: [
      ...looks.map((name) => ({ label: spaced(name), checked: now.size === 1 && now.has(name), run: () => visual.lookAll(name) })),
      null,
      { label: t("As before"), checked: now.size === 1 && now.has(null), run: () => visual.lookAll(null) },
    ],
  };
  return [by, ...(looks.length > 0 ? [how] : [])];
}

/** What can be done with all the lines that are selected. */
export function commandsOfLines(visual: Visual): Commands {
  return [
    ...saying(visual),
    { label: t("Read who speaks out of the words…"), icon: "speech", run: () => visual.convert("dialogue") },
    { label: t("Make them the options of a choice…"), icon: "choice", run: () => visual.convert("choice") },
  ];
}

/** What can be done with the block that starts at `start`. */
export function commandsOf(visual: Visual, start: number): Commands {
  const node = visual.blockAt(start);
  if (!node) return [];
  const chip = isChip(node);
  const { blocks } = visual.lines();
  const selected = blocks.length > 1 && blocks.includes(node);
  const move = (run: () => void) => () => {
    visual.goToStart(start);
    run();
  };
  const form = CARDS.has(node.type) || node.type === "dialogue_block" || node.type === "choice_block";
  return [
    ...(selected ? [{ caption: t("%{count} lines", { count: blocks.length }) }, ...commandsOfLines(visual), null] : isLine(node) ? [...atLine(visual, start), null] : []),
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
