import { cleanup, effect, type JSX, Overlay, Scroll, type ScrollRef, signal, Text, View } from "nsh";
import {
  Button as Base,
  deleteRange,
  RichEditor,
  type RichEditorRef,
  setMark,
  setSuggestionOpen,
  toggleMark,
  unsetMark,
} from "nsh/base";

import type { Buffer } from "../buffer";
import type { DocNode } from "../native/types";
import type { Studio } from "../studio";
import { Button, ColorInput, type Commands, Icon, IconButton, Menu, Popover, POPUP, RING, Slider } from "../ui";
import { VIEWS } from "./Blocks";
import { blockAt, CARDS, sizeOf, startOf } from "./document";
import { type InlineInsert, inlineInserts, type Insert, inserts } from "./insert";
import { type Trigger, TRIGGERS, Visual } from "./visual";

interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

const TEXT = "text-script text-foreground";

/** Where text starts, past the column of the speakers. In a narrow pane they stand above their lines. */
const COLUMN = "ml-31 @max-[460px]:ml-2";

const CLASSES = {
  root: "outline-none",
  content: "min-h-full w-full max-w-240 pt-6 pr-7 pb-40 pl-9",
  caret: "bg-accent",
  selection: "bg-accent/20",
  placeholder: "text-faint",
  dropCursor: "h-0.5 rounded-full bg-accent",
  gapCursor: "bg-accent",
  selectedNode: "",
  nodes: {
    scene_header: "pb-3 pl-2",
    label_heading: "pl-2 pb-1",
    narration_block: `${COLUMN} py-1.5 ${TEXT}`,
    dialogue_block: "flex-row gap-3 py-1.5 @max-[460px]:flex-col @max-[460px]:gap-0",
    speaker: "w-28 @max-[460px]:w-full",
    line: `flex-1 ${TEXT} @max-[460px]:flex-none @max-[460px]:ml-2`,
    directive_card: `${COLUMN} py-0.5`,
    call_block: `${COLUMN} py-0.5`,
    choice_block: `${COLUMN} my-1.5 gap-1 rounded-(--radius-card) border border-border bg-card p-1.5`,
    choice_option: "flex-row items-start gap-3 rounded-(--radius-control) px-2 py-0.5",
    option_text: `flex-1 font-medium ${TEXT}`,
    comment_block: `${COLUMN} my-1 border-l-2 border-border py-0.5 pl-3 text-body text-muted-foreground italic`,
    raw_block: `${COLUMN} my-1 rounded-(--radius-control) border border-warning/50 bg-warning/5 px-3 py-2 font-mono text-body text-foreground`,
  },
  marks: {
    speed: "underline decoration-dotted decoration-ring",
    size: "font-semibold",
    shake: "bg-warning/15",
    wave: "bg-tip/10",
    color: "font-medium",
  },
};

export interface VisualEditorProps {
  studio: Studio;
  buffer: Buffer;
  /** Whether it is the editor in view. */
  shown: () => boolean;
}

/** A scene as lines, cards and menus. */
export function VisualEditor(props: VisualEditorProps): JSX.Element {
  const { studio, buffer } = props;
  const visual = new Visual(studio, buffer, VIEWS);
  const { editor } = visual;
  cleanup(() => visual.leave());
  let ref: RichEditorRef | undefined;
  visual.shown = props.shown;
  visual.reveal = (position) => ref?.scrollToPosition(position, { block: "nearest" });

  // Coming into view: what others wrote is taken in, and the caret goes where it was in the other editor.
  effect(() => {
    if (!props.shown()) return;
    queueMicrotask(() => {
      visual.catchUp();
      const caret = studio.caret();
      if (caret?.file !== buffer.file) return visual.look();
      const start = visual.goTo(caret.at);
      requestAnimationFrame(() => ref?.scrollToPosition(start, { block: "center", animated: false }));
    });
  });
  let visited = 0;
  effect(() => {
    const visit = studio.visit();
    if (visit === null || visit.id === visited || visit.file !== buffer.file || !props.shown()) return;
    visited = visit.id;
    queueMicrotask(() => {
      visual.catchUp();
      const start = visual.goTo(visit.at);
      requestAnimationFrame(() => {
        ref?.scrollToPosition(start, { block: "center" });
        if (visit.focus) editor.focus();
      });
    });
  });
  const typing = suggestions(visual);
  const handle = signal<{ start: number; y: number; height: number } | null>(null);
  const carried = signal<{ x: number; y: number; text: string } | null>(null);
  const follow = (page: { x: number; y: number }) => {
    if (carried() !== null) return;
    const position = editor.posAtPageCoords(page);
    if (position === null) return;
    const blocks = visual.blocks();
    const index = blockAt(blocks, position);
    const start = startOf(blocks, index);
    const rect = editor.nodeRect(start) as Rect | null;
    if (!rect || blocks[index]!.type === "scene_header") return handle.set(null);
    const now = handle();
    if (now?.start !== start || now.y !== rect.y) handle.set({ start, y: rect.y, height: rect.height });
  };
  editor.on("update", () => carried() === null && handle.set(null));

  const marking = () => {
    visual.revision();
    const { type, anchor, head } = editor.selection;
    if (type !== "text" || anchor === head) return false;
    const parent = (editor.resolve(anchor!) as { parent: string }).parent;
    return ["narration_block", "line", "option_text"].includes(parent);
  };

  return (
    <View class="@container flex-1" onMouseMove={({ pagePosition }) => follow(pagePosition)}>
      <RichEditor
        ref={(made) => {
          ref = made;
        }}
        editor={editor}
        accessibilityLabel="Scene"
        class="flex-1"
        classes={CLASSES}
        placeholders={{
          narration_block: "Write, or press / for characters and staging",
          comment_block: "A note to yourself",
          option_text: "What the player can choose",
          line: "…",
        }}
        includeChildren
        scrollMargin={{ top: 24, bottom: 48 }}
        bubbleMenuPlacement={typing.open() ? "bottom" : "top"}
        bubbleMenuOffset={6}
        bubbleMenu={
          <>
            <If when={typing.open()}>
              <Suggestions typing={typing} />
            </If>
            <If when={!typing.open() && marking()}>
              <MarkBar visual={visual} />
            </If>
          </>
        }
        contentLayer={
          <If when={handle()}>
            {(at) => (
              <View class="absolute left-2.5" style={{ top: at().y + (at().height > 40 ? 6 : Math.max(0, (at().height - 24) / 2)) }}>
                <Grip visual={visual} start={at().start} onCarry={(to) => carried.set(to)} />
              </View>
            )}
          </If>
        }
      />
      <If when={carried()}>
        {(at) => (
          <Overlay anchor={{ x: at().x, y: at().y }} placement="right" align="start" offset={14} style={{ pointerEvents: "none" }}>
            <View class="max-w-80 rounded-(--radius-control) border border-border bg-popover px-3 py-1.5 shadow-lg">
              <Text class="truncate text-body text-popover-foreground">{at().text}</Text>
            </View>
          </Overlay>
        )}
      </If>
    </View>
  );
}

// The handle of a block

/** What a block says, in a few words. */
function gist(node: DocNode): string {
  if (node.type === "text") return node.text ?? "";
  if (node.type === "directive_card" || node.type === "call_block") return String(node.attrs?.["source"] ?? "");
  if (node.type === "label_heading") return String(node.attrs?.["title"] || node.attrs?.["label"]);
  if (node.type === "speaker") return `${String(node.attrs?.["speaker"] ?? "")}:`;
  return (node.content ?? []).map(gist).filter(Boolean).join(" ");
}

function Grip(props: {
  visual: Visual;
  start: number;
  onCarry: (to: { x: number; y: number; text: string } | null) => void;
}): JSX.Element {
  const { visual } = props;
  const { editor } = visual;
  let text = "";
  const block = () => editor.nodeAt(props.start) as DocNode | null;
  const move = (key: "up" | "down") => {
    visual.goToStart(props.start);
    visual.move(key === "down");
  };
  const commands = (): Commands => {
    const node = block();
    if (!node) return [];
    const form = CARDS.has(node.type) || node.type === "dialogue_block";
    return [
      ...(form
        ? [
            {
              label: "Change it",
              icon: "panel" as const,
              keys: "mod+enter",
              run: () => visual.open(node.type === "dialogue_block" ? props.start + 1 : props.start),
            },
            null,
          ]
        : []),
      {
        label: "Write below",
        icon: "plus",
        run: () => {
          visual.goToStart(props.start);
          visual.insert([{ type: "narration_block" }]);
        },
      },
      { label: "Copy below", icon: "layers", run: () => visual.duplicate(props.start) },
      { label: "Move up", keys: "alt+up", run: () => move("up") },
      { label: "Move down", keys: "alt+down", run: () => move("down") },
      null,
      { label: "Remove", icon: "trash", danger: true, run: () => visual.remove(props.start) },
    ];
  };
  return (
    <Menu
      commands={commands()}
      trigger={
        <View
          accessibilityLabel="Block"
          class={`h-6 w-5 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
          onMoveShouldSetResponder={(_, moved) => Math.hypot(moved.dx, moved.dy) > 4}
          onResponderTerminationRequest={() => false}
          onResponderGrant={({ pageX, pageY }) => {
            const node = block();
            text = node ? gist(node).slice(0, 80) || "An empty line" : "";
            props.onCarry({ x: pageX, y: pageY, text });
            editor.dragBlock(props.start, { x: pageX, y: pageY });
            return true;
          }}
          onResponderMove={({ pageX, pageY }) => {
            props.onCarry({ x: pageX, y: pageY, text });
            editor.dragTo({ x: pageX, y: pageY });
          }}
          onResponderRelease={() => {
            editor.endDrag();
            props.onCarry(null);
          }}
          onResponderTerminate={() => {
            editor.endDrag();
            props.onCarry(null);
          }}
        >
          <Icon name="grip" size="sm" class="tint-faint" />
        </View>
      }
    />
  );
}

// The menu that typing opens

type Choice = { group: string; title: string; hint: string; icon?: Insert["icon"]; swatch?: string; run: () => void };

interface Typing {
  open: () => boolean;
  choices: () => Choice[];
  index: () => number;
  point: (index: number) => void;
}

/** What `/`, `@` and `{` offer for what is typed after them. */
function suggestions(visual: Visual): Typing {
  const { editor, studio } = visual;
  const active = signal<{ key: Trigger; query: string; from: number; to: number } | null>(null);
  const index = signal(0);
  // The keys of the menus only count up: those that were answered.
  const seen = new Map<Trigger, number>();

  const offered = (key: Trigger, query: string): Choice[] => {
    const words = query.toLowerCase().trim();
    const replace = (write: () => void) => () => {
      const at = active();
      active.set(null);
      if (at) editor.run(deleteRange({ from: at.from, to: at.to }));
      write();
      editor.focus();
    };
    if (key === "tag") {
      return inlineInserts(studio)
        .filter(({ title, source }: InlineInsert) => `${title} ${source}`.toLowerCase().includes(words))
        .map(({ title, hint, icon, source }) => ({
          group: "In the line",
          title,
          hint,
          icon,
          run: replace(() => editor.insertContent({ type: "tag", attrs: { source } })),
        }));
    }
    const all = inserts(studio);
    const starts = (insert: Insert) =>
      insert.title.toLowerCase().startsWith(words) || insert.keywords.toLowerCase().startsWith(words);
    const fits = (insert: Insert) =>
      insert.title.toLowerCase().includes(words) || insert.keywords.toLowerCase().includes(words);
    const found = words === "" ? all : [...all.filter(starts), ...all.filter((insert) => !starts(insert) && fits(insert))];
    return found.map(({ group, title, hint, icon, swatch, form, make }) => ({
      group,
      title,
      hint,
      icon,
      swatch,
      run: replace(() => visual.insert(make(), { form })),
    }));
  };
  const choices = () => {
    const at = active();
    return at === null ? [] : offered(at.key, at.query);
  };

  editor.on("revision", () => {
    for (const { key } of TRIGGERS) {
      const state = editor.suggestion(key);
      if (!state?.active) continue;
      const at = editor.resolve(state.range.from) as { parent: string };
      const fits = at.parent === "narration_block" || (key === "tag" && ["line", "option_text"].includes(at.parent));
      const query = state.query ?? "";
      const found = fits ? offered(key, query) : [];
      if (found.length === 0) {
        if (state.open) editor.run(setSuggestionOpen(false, key));
        active.set(null);
        return;
      }
      if (!state.open) editor.run(setSuggestionOpen(true, key));
      const before = active();
      if (before?.key !== key || before.query !== query) index.set(0);
      active.set({ key, query, from: state.range.from, to: state.range.to });
      if (state.keyCount > (seen.get(key) ?? 0)) {
        seen.set(key, state.keyCount);
        if (state.lastKey === "ArrowDown") index.set((index() + 1) % found.length);
        else if (state.lastKey === "ArrowUp") index.set((index() + found.length - 1) % found.length);
        else found[Math.min(index(), found.length - 1)]!.run();
      }
      return;
    }
    active.set(null);
  });
  return { open: () => active() !== null, choices, index, point: (at) => index.set(at) };
}

const ROW = 36;
const HEADING = 26;

function Suggestions(props: { typing: Typing }): JSX.Element {
  const { typing } = props;
  let list: ScrollRef | undefined;
  const choices = () => typing.choices();
  const heads = (index: number) => index === 0 || choices()[index - 1]?.group !== choices()[index]?.group;
  // The arrows move past what is in view.
  effect(() => {
    const at = typing.index();
    let top = 0;
    for (let index = 0; index <= at; index += 1) top += (heads(index) ? HEADING : 0) + (index < at ? ROW : 0);
    list?.scrollTo({ y: at === 0 ? 0 : Math.max(0, top - 120), animated: false });
  });
  return (
    <View
      role="listbox"
      accessibilityLabel="What to write"
      class={`w-80 ${POPUP.popupClass}`}
    >
      <Scroll
        ref={(ref) => {
          list = ref;
        }}
        class="max-h-72"
        keyboardShouldPersistTaps="always"
      >
        <Each of={choices()} key={(choice) => `${choice.group}:${choice.title}`}>
          {(choice, index) => (
            <View>
              <If when={heads(index())}>
                <Text class="px-2 pt-2 pb-1 text-note font-medium text-faint">{choice().group}</Text>
              </If>
              <Base
                role="option"
                accessibilityLabel={choice().title}
                accessibilityState={{ selected: typing.index() === index() }}
                onMouseMove={() => typing.point(index())}
                onPress={() => choice().run()}
                class={`h-9 flex-row items-center gap-2.5 rounded-(--radius-control) px-2 ${typing.index() === index() ? "bg-hover" : ""} active:bg-press`}
              >
                <View class="w-4 items-center">
                  <If when={choice().icon}>{(icon) => <Icon name={icon()} size="sm" class="tint-muted-foreground" />}</If>
                  <If when={choice().swatch}>
                    {(color) => <View class="size-2.5 rounded-full" style={{ backgroundColor: color() }} />}
                  </If>
                </View>
                <Text class="shrink-0 text-body text-popover-foreground">{choice().title}</Text>
                <Text class="truncate flex-1 text-right text-note text-faint">{choice().hint}</Text>
              </Base>
            </View>
          )}
        </Each>
      </Scroll>
    </View>
  );
}

// The bar over selected text

function MarkBar(props: { visual: Visual }): JSX.Element {
  const { editor, revision } = props.visual;
  const active = (mark: string) => {
    revision();
    return editor.isActive(mark);
  };
  const factor = (mark: string, usual: number) => {
    revision();
    const { factor } = editor.getAttributes(mark) as { factor?: number };
    return editor.isActive(mark) && factor !== undefined ? factor : usual;
  };
  const color = () => {
    revision();
    return (editor.getAttributes("color") as { color?: string }).color ?? "#d1492e";
  };
  const Toggle = (toggle: { mark: string; label: string }) => (
    <Base
      accessibilityLabel={toggle.label}
      accessibilityState={{ selected: active(toggle.mark) }}
      onPress={() => editor.run(toggleMark(toggle.mark))}
      class={`h-8 items-center justify-center rounded-(--radius-control) px-2 ${active(toggle.mark) ? "bg-chosen" : "hover:bg-hover"} active:bg-press ${RING}`}
    >
      <Text class={`text-body ${active(toggle.mark) ? "font-medium text-accent" : "text-popover-foreground"}`}>{toggle.label}</Text>
    </Base>
  );
  const Factor = (of: { mark: string; label: string; min: number; max: number }) => (
    <Popover
      label={of.label}
      trigger={
        <View
          accessibilityLabel={of.label}
          class={`h-8 flex-row items-center gap-1 rounded-(--radius-control) px-2 ${active(of.mark) ? "bg-chosen" : "hover:bg-hover"} active:bg-press ${RING}`}
        >
          <Text class={`text-body ${active(of.mark) ? "font-medium text-accent" : "text-popover-foreground"}`}>
            {active(of.mark) ? `${of.label} ${factor(of.mark, 1)}` : of.label}
          </Text>
        </View>
      }
    >
      <View class="w-60 gap-3">
        <Slider
          label={of.label}
          min={of.min}
          max={of.max}
          step={0.1}
          format={(value) => `${value.toFixed(1)}×`}
          value={factor(of.mark, 1)}
          onChange={(value) => {
            const rounded = Math.round(value * 10) / 10;
            editor.run(rounded === 1 ? unsetMark(of.mark) : setMark(of.mark, { factor: rounded }));
          }}
        />
      </View>
    </Popover>
  );
  return (
    <View
      role="toolbar"
      accessibilityLabel="Text"
      class={`flex-row items-center gap-0.5 ${POPUP.popupClass}`}
    >
      <Factor mark="speed" label="Speed" min={0.1} max={4} />
      <Factor mark="size" label="Size" min={0.5} max={2.5} />
      <Toggle mark="shake" label="Shake" />
      <Toggle mark="wave" label="Wave" />
      <View class="mx-1 h-4 w-px bg-border" />
      <Popover
        label="Color"
        trigger={
          <View
            accessibilityLabel="Color"
            class={`h-8 flex-row items-center gap-1.5 rounded-(--radius-control) px-2 ${active("color") ? "bg-chosen" : "hover:bg-hover"} active:bg-press ${RING}`}
          >
            <View class="size-3 rounded-full border border-input" style={{ backgroundColor: color() }} />
            <Text class="text-body text-popover-foreground">Color</Text>
          </View>
        }
      >
        <View class="w-60 gap-3">
          <ColorInput label="Color of the text" value={color()} onChange={(value) => editor.run(setMark("color", { color: value }))} />
          <If when={active("color")}>
            <Button size="sm" class="self-start" onPress={() => editor.run(unsetMark("color"))}>
              As the rest
            </Button>
          </If>
        </View>
      </Popover>
    </View>
  );
}
