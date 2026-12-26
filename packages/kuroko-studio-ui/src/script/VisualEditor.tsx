import { cleanup, computed, effect, type JSX, Overlay, Scroll, type ScrollRef, signal, Text, View, untracked, type ViewRef, windowSize } from "nsh";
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
import { type Point, Spot } from "../library/hand";
import { HEARD, hear } from "../library/hearing";
import type { Item } from "../library/items";
import { follow as after } from "kuroko-player-ui";

import { arrangement, drawerOpen, stageOpen } from "../arrangement";
import { colorsOf } from "../look/colors";
import type { Studio } from "../studio";
import { Button, ColorInput, Icon, type IconName, Menu, Popover, POPUP, RING, Slider, Tooltip } from "../ui";
import { t, w } from "../words";
import { COLUMN, VIEWS } from "./Blocks";
import { commandsOf, commandsOfLines } from "./commands";
import { blockAt, startOf } from "./document";
import { characterOf } from "./glance";
import { type InlineInsert, inlineInserts, matching, wrote } from "./insert";
import { Between, Guides, MoreOptions, Playhead, Heard, Sign } from "./Margin";
import { type Gap, isChip, type Rect, type Trigger, TRIGGERS, Visual } from "./visual";

const TEXT = "text-script text-foreground";

/** How wide the page is at most, with its sides: a line is good to read, also without the stage. */
const PAGE = 864;
const SIDES = { left: 48, right: 32 };
/** What the margin on the left has, from its edge: the handle of a block or the way to put something in, and the mark of the stage. */
const MARGIN = { handle: 8, playhead: 32 };

const CLASSES = {
  root: "outline-none",
  content: "min-h-full w-full pt-2 pb-40",
  caret: "bg-accent",
  selection: "bg-accent/20",
  placeholder: "text-faint",
  dropCursor: "h-0.5 rounded-full bg-accent",
  gapCursor: "bg-accent",
  selectedNode: "",
  nodes: {
    scene_header: "pl-2",
    label_heading: "pl-2 pb-1",
    narration_block: `${COLUMN} py-1.5 ${TEXT}`,
    // Beside the words where these keep a good measure, else above them.
    dialogue_block: "flex-col py-1.5 @min-[640px]:flex-row @min-[640px]:gap-2",
    speaker: "w-full @min-[640px]:w-40",
    line: `ml-2 ${TEXT} @min-[640px]:ml-0 @min-[640px]:flex-1`,
    // Below the options is the way to another one: `MoreOptions`.
    choice_block: `${COLUMN} gap-1.5 pt-1.5 pb-10`,
    choice_option: "gap-0.5 rounded-(--radius-card) border border-border bg-card px-2 pt-1 pb-1.5",
    option_text: `px-1 font-medium ${TEXT}`,
    comment_block: `${COLUMN} py-1.5 text-body text-faint italic`,
    raw_block: `${COLUMN} py-1.5 font-mono text-body text-warning`,
  },
  marks: {
    speed: "underline decoration-dotted decoration-ring",
    size: "bg-muted",
    font: "bg-accent/10",
    bold: "font-bold",
    italic: "italic",
    shake: "bg-warning/15",
    wave: "bg-tip/10",
    color: "font-medium",
  },
};

/** How near the pointer is to an edge of the script when that scrolls, and how far it goes in a frame at the most. */
const PULL = { near: 44, by: 14 };

/** A scene with more blocks than these is laid out in parts, as it is scrolled. */
const WHOLE = 300;
/** How far above the lower edge the line at the caret is at least, when the page becomes lower. */
const UNDER = 120;
/** How long the page is held in its place at the most, while it is laid out anew. */
const HELD_MS = 1000;

/** Once what changed is laid out. */
const afterLayout = (run: () => void) => requestAnimationFrame(() => requestAnimationFrame(run));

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
    // Where in the line it was, if this editor was the last one in it.
    const last = untracked(() => studio.caretIn(buffer.file));
    queueMicrotask(() => {
      visual.catchUp();
      const caret = studio.caret();
      if (caret?.file !== buffer.file) return visual.look();
      const start = visual.comeBack(caret.at, last?.at.line === caret.at.line ? last.mark : null);
      requestAnimationFrame(() => ref?.scrollToPosition(start, { block: "center", animated: false }));
    });
  });
  effect(() => {
    if (!props.shown()) return;
    const caret = () => {
      const now = visual.caret();
      return now && { at: now.at, mark: { ...now.mark, top: top(visual.current().start) } };
    };
    const commands = () => commandsOf(visual, visual.current().start);
    cleanup(studio.inView({ file: buffer.file, caret, commands, retrace: (again) => visual.retrace(again), type: (tag) => visual.type(tag), put: (blocks) => visual.insert(blocks) }));
  });
  effect(() => visual.join(props.shown() && studio.joined(false), props.shown() && studio.joined(true)));
  let visited = 0;
  effect(() => {
    const visit = studio.visit();
    if (visit === null || visit.id === visited || visit.file !== buffer.file || !props.shown()) return;
    visited = visit.id;
    letGo();
    queueMicrotask(() => {
      visual.catchUp();
      const start = visual.comeBack(visit.at, visit.mark);
      visual.led();
      requestAnimationFrame(() => {
        ref?.scrollToPosition(start, { block: "center", animated: visit.mark === null });
        if (visit.focus) editor.focus();
        const before = visit.mark?.top ?? null;
        if (before === null) return;
        // The page is scrolled as it was, too.
        held = { start, before, height: high };
        clearTimeout(ending);
        ending = setTimeout(letGo, HELD_MS);
        afterLayout(settle);
      });
    });
  });
  let view: ViewRef | undefined;
  const spot = new Spot(() => view);
  /** What is dragged to an edge of the script brings on what is past it. */
  let pulling: { page: Point; by: number } | null = null;
  const pull = async () => {
    if (pulling === null || !ref) return;
    const { y } = await ref.scrollOffset();
    if (pulling === null) return;
    ref.setScrollOffset({ x: 0, y: Math.max(0, y + pulling.by) });
    requestAnimationFrame(() => {
      if (pulling === null) return;
      studio.hand.carry(pulling.page);
      void pull();
    });
  };
  const nearEdge = (page: Point) => {
    const { y, height } = spot.rect()!;
    const [above, below] = [page.y - y, y + height - page.y];
    const deep = 1 - Math.min(above, below) / PULL.near;
    const idle = pulling === null;
    pulling = deep <= 0 ? null : { page, by: Math.round(PULL.by * deep) * (above < below ? -1 : 1) };
    if (idle && pulling !== null) requestAnimationFrame(() => void pull());
  };
  cleanup(
    studio.hand.place({
      over: (item, page) => {
        if (!props.shown() || !spot.has(page)) return null;
        nearEdge(page);
        return visual.over(item, page);
      },
      leave: () => {
        pulling = null;
        visual.leaveOver();
      },
      drop: (item) => {
        pulling = null;
        studio.toScript();
        visual.drop(item);
      },
    }),
  );
  const typing = suggestions(visual);
  const handle = signal<{ start: number; y: number; height: number } | null>(null);
  /** The place between two blocks that the pointer is near. */
  const near = signal<Gap | null>(null);
  /** Changes when the blocks may be somewhere else on the page. */
  const laid = signal(0);
  const relaid = () => laid.update((times) => times + 1);
  let scrolled = 0;
  let high = 0;
  const top = (start: number): number | null => {
    const [rect, box] = [editor.pageNodeRect(start) as Rect | null, spot.rect()];
    return rect === null || !box ? null : rect.y - box.y;
  };
  /** The block that stays where it was, how far down that is, and how high the page was then. */
  let held: { start: number; before: number; height: number } | null = null;
  let ending: number | undefined;
  const letGo = () => {
    clearTimeout(ending);
    held = null;
  };
  cleanup(letGo);
  /** Brings what is held back to its place. The lines may be broken anew long after the window has its size, and more than once. */
  const settle = () => {
    if (held === null) return;
    const now = top(held.start);
    // In a window that is less high now it would be below what is seen.
    const there = high < held.height ? Math.max(0, Math.min(held.before, high - UNDER)) : held.before;
    if (now !== null && Math.abs(now - there) >= 1) ref?.setScrollOffset({ x: 0, y: Math.max(0, scrolled + now - there) });
  };
  /** Another arrangement breaks the lines elsewhere: the one at the caret stays where it was, or else the first in view. */
  const holdPlace = () => {
    const box = spot.rect();
    if (!props.shown() || !box) return;
    if (held === null) {
      const seen = (start: number) => {
        const at = top(start);
        return at !== null && at >= 0 && at < box.height;
      };
      const blocks = visual.blocks();
      const caret = visual.current().start;
      const start = seen(caret) ? caret : blocks.map((_, index) => startOf(blocks, index)).find(seen);
      if (start === undefined) return;
      held = { start, before: top(start)!, height: box.height };
    }
    clearTimeout(ending);
    ending = setTimeout(letGo, HELD_MS);
    afterLayout(settle);
  };
  after(
    () => `${arrangement(studio)} ${drawerOpen(studio)} ${stageOpen(studio)} ${studio.references.kept().length} ${windowSize().width}`,
    holdPlace,
  );
  const { carried, aimed } = visual;
  const width = signal(0);
  /** What is left beside the page. It is padding: input methods open where the editor has the caret, from its left edge. */
  const beside = computed(() => Math.max(0, Math.round((width() - PAGE) / 2)));
  // A card between others has its own mark of where it lands.
  const classes = computed(() => (aimed() === null ? CLASSES : { ...CLASSES, dropCursor: "opacity-0" }));
  const follow = (page: { x: number; y: number }) => {
    if (carried() !== null || studio.hand.holding()) return;
    const position = editor.posAtPageCoords(page);
    if (position === null) return;
    const blocks = visual.blocks();
    const index = blockAt(blocks, position);
    const start = startOf(blocks, index);
    const rect = editor.nodeRect(start) as Rect | null;
    const there = editor.pageNodeRect(start) as Rect | null;
    const gap = there && visual.gap(index, page.y > there.y + there.height / 2);
    if (gap?.at !== near()?.at || gap?.y !== near()?.y) near.set(gap);
    // The cards of a row are handles themselves.
    if (!rect || blocks[index]!.type === "scene_header" || isChip(blocks[index]!)) return handle.set(null);
    const now = handle();
    if (now?.start !== start || now.y !== rect.y) handle.set({ start, y: rect.y, height: rect.height });
  };
  editor.on("selectionUpdate", letGo);
  editor.on("update", () => {
    letGo();
    if (carried() !== null) return;
    handle.set(null);
    near.set(null);
    afterLayout(relaid);
  });

  const marking = () => {
    visual.revision();
    return visual.marking();
  };

  return (
    <View
      ref={(made) => {
        view = made;
      }}
      class="@container flex-1"
      onLayout={({ bounds }) => {
        width.set(bounds.size.width);
        high = bounds.size.height;
        // It is known when it is asked for the next time.
        spot.rect();
        afterLayout(relaid);
        afterLayout(settle);
      }}
      onWheel={letGo}
      onMouseMove={({ pagePosition }) => follow(pagePosition)}
      onMouseLeave={() => near.set(null)}
    >
      <RichEditor
        ref={(made) => {
          ref = made;
        }}
        editor={editor}
        accessibilityLabel={t("Scene")}
        class="flex-1"
        classes={classes()}
        styles={{ content: { paddingLeft: SIDES.left + beside(), paddingRight: SIDES.right + beside() } }}
        placeholders={{
          narration_block: t("Write. Tab for who says it, / for staging and choices"),
          comment_block: t("A note to yourself"),
          option_text: t("What the player can choose"),
          line: "…",
        }}
        includeChildren
        onContentSizeChange={() => {
          relaid();
          afterLayout(settle);
        }}
        onScroll={({ offset }) => {
          scrolled = offset.y;
          // Of a long scene only what is near is laid out.
          if (visual.blocks().length > WHOLE) relaid();
        }}
        scrollMargin={{ top: 24, bottom: 48 }}
        bubbleMenuPlacement={typing.open() ? "bottom" : "top"}
        bubbleMenuOffset={6}
        bubbleMenu={
          <>
            <If when={typing.open()}>
              <Suggestions studio={studio} typing={typing} />
            </If>
            <If when={!typing.open() && marking()}>
              <MarkBar visual={visual} />
            </If>
          </>
        }
        contentLayer={
          <>
            <Guides visual={visual} laid={laid} />
            <MoreOptions visual={visual} laid={laid} />
            <Playhead visual={visual} laid={laid} left={beside() + MARGIN.playhead} />
            <Between visual={visual} laid={laid} left={beside() + MARGIN.handle} right={beside() + SIDES.right} near={near()} />
            <If when={handle()}>
              {(at) => (
                <View class="absolute" style={{ left: beside() + MARGIN.handle, top: at().y + (at().height > 40 ? 6 : Math.max(0, (at().height - 24) / 2)) }}>
                  <Grip visual={visual} start={at().start} />
                </View>
              )}
            </If>
            <If when={aimed()}>
              {(at) => (
                <View
                  testID="aim"
                  class={`pointer-events-none absolute ${at().around ? "rounded-(--radius-control) border-2 border-accent bg-chosen" : "rounded-full bg-accent"}`}
                  style={{ left: at().x, top: at().y, width: at().width, height: at().height }}
                />
              )}
            </If>
          </>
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

function Grip(props: { visual: Visual; start: number }): JSX.Element {
  const { visual } = props;
  return (
    <Menu
      commands={commandsOf(visual, props.start)}
      trigger={
        <View
          accessibilityLabel={t("Block")}
          class={`h-6 w-5 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
          onMoveShouldSetResponder={(_, moved) => Math.hypot(moved.dx, moved.dy) > 4}
          onResponderTerminationRequest={() => false}
          onResponderGrant={({ pageX, pageY }) => {
            visual.lift(props.start, { x: pageX, y: pageY });
            return true;
          }}
          onResponderMove={({ pageX, pageY }) => visual.carry({ x: pageX, y: pageY })}
          onResponderRelease={() => visual.letGo()}
          onResponderTerminate={() => visual.letGo()}
        >
          <Icon name="grip" size="sm" class="tint-faint" />
        </View>
      }
    />
  );
}

// The menu that typing opens

type Choice = { id: string; group: string; title: string; hint: string; icon?: IconName; swatch?: string; item?: Item; run: () => void };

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
          id: source,
          group: t("In the line"),
          title,
          hint,
          icon,
          run: replace(() => editor.insertContent({ type: "tag", attrs: { source } })),
        }));
    }
    if (key === "face") {
      const { block, start } = visual.current();
      const who = characterOf(studio, String(block.content?.[0]?.attrs?.["speaker"] ?? ""));
      const faces = Object.keys(who?.expressions ?? {}).filter((name) => name.replaceAll("_", " ").toLowerCase().includes(words));
      return faces.map((expression) => ({
        id: expression,
        group: t("How %{name} says it", { name: who!.name }),
        title: expression.replaceAll("_", " "),
        hint: "",
        swatch: who!.theme_color,
        item: { kind: "character", key: who!.id, expression },
        run: replace(() => visual.change(start + 1, { expression })),
      }));
    }
    return matching(studio, query, key === "at" ? "cast" : "story").map((insert) => ({
      ...insert,
      run: replace(() => {
        wrote(studio, insert);
        visual.insert(insert.make());
      }),
    }));
  };
  const choices = () => {
    const at = active();
    return at === null ? [] : offered(at.key, at.query);
  };

  visual.audition = () => {
    const item = choices()[index()]?.item;
    if (item === undefined || active() === null) return false;
    if (HEARD.includes(item.kind)) hear(studio, item);
    else studio.viewer.show(item);
    // The keys of the menu are not those of the line below it.
    return true;
  };

  editor.on("revision", () => {
    for (const { key } of TRIGGERS) {
      const state = editor.suggestion(key);
      if (!state?.active) continue;
      const at = editor.resolve(state.range.from) as { parent: string };
      const inside = { slash: ["narration_block"], at: ["narration_block"], face: ["line"], tag: ["narration_block", "line", "option_text"] };
      const fits = inside[key].includes(at.parent);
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

function Suggestions(props: { studio: Studio; typing: Typing }): JSX.Element {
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
      accessibilityLabel={t("What to write")}
      class={`w-80 ${POPUP.popupClass}`}
    >
      <Scroll
        ref={(ref) => {
          list = ref;
        }}
        class="max-h-72"
        keyboardShouldPersistTaps="always"
      >
        <Each of={choices()} key={(choice) => choice.id}>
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
                <Sign studio={props.studio} icon={choice().icon} swatch={choice().swatch} item={choice().item} />
                <Text class="shrink-0 text-body text-popover-foreground">{choice().title}</Text>
                <Text class="truncate flex-1 text-right text-note text-faint">{choice().hint}</Text>
                <Heard studio={props.studio} item={choice().item} />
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
  const { studio } = props.visual;
  const fonts = () => Object.keys(studio.snapshot().look.fonts);
  const font = () => {
    revision();
    return editor.isActive("font") ? ((editor.getAttributes("font") as { font?: string }).font ?? null) : null;
  };
  const glossary = () => studio.snapshot().glossary;
  const lines = () => {
    revision();
    return props.visual.lines().blocks.length;
  };
  /** Something of the bar that opens a menu. */
  const Opens = (menu: { label: string; on?: boolean }) => (
    <View
      accessibilityLabel={menu.label}
      class={`h-8 flex-row items-center gap-1 rounded-(--radius-control) pr-1.5 pl-2 ${menu.on ? "bg-chosen" : "hover:bg-hover"} active:bg-press ${RING}`}
    >
      <Text class={`text-body ${menu.on ? "font-medium text-accent" : "text-popover-foreground"}`}>{menu.label}</Text>
      <Icon name="chevronDown" size="sm" class="tint-faint" />
    </View>
  );
  const Toggle = (toggle: { mark: string; label: string; letter?: string; class?: string }) => (
    <Base
      accessibilityLabel={toggle.label}
      accessibilityState={{ selected: active(toggle.mark) }}
      onPress={() => {
        editor.run(toggleMark(toggle.mark));
        editor.focus();
      }}
      class={`h-8 items-center justify-center rounded-(--radius-control) px-2 ${active(toggle.mark) ? "bg-chosen" : "hover:bg-hover"} active:bg-press ${RING}`}
    >
      <Text class={`text-body ${active(toggle.mark) ? "font-medium text-accent" : "text-popover-foreground"} ${toggle.class ?? ""}`}>
        {toggle.letter ?? toggle.label}
      </Text>
      <If when={toggle.letter}>
        <Tooltip label={toggle.label} keys={`mod+${toggle.letter!.toLowerCase()}`} />
      </If>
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
      accessibilityLabel={t("Text")}
      class={`flex-row items-center gap-0.5 ${POPUP.popupClass}`}
    >
      <Toggle mark="bold" label={t("Bold")} letter="B" class="min-w-4 text-center font-bold" />
      <Toggle mark="italic" label={t("Italic")} letter="I" class="min-w-4 text-center italic" />
      <If when={fonts().length > 0 || font() !== null}>
        <Menu
          commands={[
            ...fonts().map((name) => ({
              label: name.replaceAll("_", " "),
              checked: font() === name,
              run: () => editor.run(setMark("font", { font: name })),
            })),
            null,
            { label: t("As the rest"), disabled: font() === null, run: () => editor.run(unsetMark("font")) },
          ]}
          trigger={<Opens label={font()?.replaceAll("_", " ") ?? t("Font")} on={font() !== null} />}
        />
      </If>
      <View class="mx-1 h-4 w-px bg-border" />
      <Factor mark="speed" label={t("Speed")} min={0.1} max={4} />
      <Factor mark="size" label={t("Size")} min={0.5} max={2.5} />
      <Toggle mark="shake" label={t("Shake")} />
      <Toggle mark="wave" label={t("Wave")} />
      <View class="mx-1 h-4 w-px bg-border" />
      <Popover
        label={t("Color")}
        trigger={
          <View
            accessibilityLabel={t("Color")}
            class={`h-8 flex-row items-center gap-1.5 rounded-(--radius-control) px-2 ${active("color") ? "bg-chosen" : "hover:bg-hover"} active:bg-press ${RING}`}
          >
            <View class="size-3 rounded-full border border-input" style={{ backgroundColor: color() }} />
            <Text class="text-body text-popover-foreground">{t("Color")}</Text>
          </View>
        }
      >
        <View class="w-60 gap-3">
          <ColorInput label={t("Color of the text")} swatches={colorsOf(studio.snapshot())} value={color()} onChange={(value) => editor.run(setMark("color", { color: value }))} />
          <If when={active("color")}>
            <Button size="sm" class="self-start" onPress={() => editor.run(unsetMark("color"))}>
              {t("As the rest")}
            </Button>
          </If>
        </View>
      </Popover>
      <If when={glossary().length > 0}>
        <Menu
          commands={glossary().map(({ key, title }) => ({ label: title, icon: "book" as const, run: () => props.visual.explain(key) }))}
          trigger={<Opens label={t("Explain")} />}
        />
      </If>
      <If when={lines() > 1}>
        <Menu commands={commandsOfLines(props.visual)} trigger={<Opens label={t("%{count} lines", { count: lines() })} />} />
      </If>
    </View>
  );
}
