import {
  type AnimatedNode,
  type AnimatedValue,
  Canvas,
  type CanvasRenderingContext2D,
  computed,
  createAnimatedValue,
  Easing,
  type JSX,
  type KeyEvent,
  Path2D,
  reduceMotion,
  signal,
  Text,
  token,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import { follow } from "kuroko-player-ui";

import type { Flow, Part, Way } from "../native/types";
import type { Studio } from "../studio";
import { type Commands, ContextMenu, counted, Icon, type IconName, RING, Tooltip } from "../ui";
import { type Box, Camera } from "./camera";
import { head, lineOf, type Line, type Link, linksOf, type Point, type Shift, trace, wordsAt } from "./links";

/** A wheel's line, in points. */
const WHEEL_LINE = 32;
/** How far the dots of the ground are apart. */
const DOTS = 24;
/** How near to a line the pointer has to be. */
const REACH = 14;
/** The zoom at which cards can still be read. */
const READABLE = 0.6;
const NUDGE = 8;

/** What is wrong with a part, or how the story ends there. */
export function partMark(part: Part, missing: readonly string[]): { words: string; tone: "bad" | "odd" | "end" } | null {
  if (missing.length > 0) return { words: `leads to ${missing[0]}, which is missing`, tone: "bad" };
  if (!part.reachable) return { words: "nothing leads here", tone: "odd" };
  if (part.dead_end) return { words: "the story stops here", tone: "odd" };
  if (part.endings.length === 0) return null;
  return { words: part.endings.length === 1 ? part.endings[0]! : counted(part.endings.length, "ending"), tone: "end" };
}

/** What a part leads to that is not there. */
export function missingFrom(flow: Flow, part: number): string[] {
  const [scene] = flow.parts[part]!.id.split("#");
  const gone = flow.ways.filter((way) => way.from === part && way.to === null);
  return gone.map(({ target }) => (target.startsWith(`${scene}#`) ? target.slice(scene!.length) : target));
}

/** What a way says: the words of its option, else what has to be true. */
function wordsOf(way: Way): string | null {
  if (way.option !== null) return way.option;
  return way.conditions.length > 0 ? `if ${way.conditions.join(" and ")}` : null;
}

export interface GraphRef {
  zoomBy: (factor: number) => void;
  /** Shows the whole story. */
  fit: () => void;
  /** Chooses a part and goes there. */
  choose: (id: string) => void;
  level: () => number;
}

export interface GraphProps {
  studio: Studio;
  flow: Flow;
  /** Somebody looks at it. */
  shown: boolean;
  ref: (graph: GraphRef) => void;
}

/** The parts of the story as cards on a board without edges, and the ways between them. */
export function Graph(props: GraphProps): JSX.Element {
  const { studio } = props;
  const camera = new Camera();
  const links = computed(() => linksOf(props.flow));
  const lines = computed(() => new Map(links().map((link) => [link.key, lineOf(link, props.flow.card)])));
  const paths = computed(
    () =>
      new Map(
        [...lines()].map(([key, line]) => {
          const path = new Path2D();
          trace(path, line);
          return [key, path];
        }),
      ),
  );
  /** The part, or the line, that was pressed last. */
  const chosen = signal<string | null>(null);
  const hovered = signal<string | null>(null);

  /** It was shown to somebody. */
  let looked = false;

  // What moves: a card by hand, or all of them to where they were put

  const held = signal<string | null>(null);
  const [dragX, dragY] = [createAnimatedValue(0), createAnimatedValue(0)];
  const carried: Shift = { x: dragX.div(camera.zoom), y: dragY.div(camera.zoom) };
  /** From 1, where everything was, to 0, where it is now. */
  const rest: AnimatedValue = createAnimatedValue(0);
  const shifts = signal<ReadonlyMap<string, Shift>>(new Map());
  const shift = (id: string): Shift | undefined => (held() === id ? carried : shifts().get(id));

  let before = new Map(untracked(() => props.flow.parts).map((part) => [part.id, part] as const));
  /** The card that was just put down is where it belongs. */
  let put: string | null = null;
  const settle = () => {
    const moved = new Map<string, Shift>();
    for (const part of props.flow.parts) {
      const was = before.get(part.id);
      if (was === undefined || part.id === put || (was.x === part.x && was.y === part.y)) continue;
      moved.set(part.id, { x: rest.mul(was.x - part.x), y: rest.mul(was.y - part.y) });
    }
    put = null;
    before = new Map(props.flow.parts.map((part) => [part.id, part]));
    if (moved.size === 0 || reduceMotion()) return;
    rest.set(1);
    shifts.set(moved);
    void rest.timing(0, { duration: 180, easing: Easing.out(Easing.cubic) }).then(({ finished }) => {
      if (finished) shifts.set(new Map());
    });
  };
  follow(
    () => props.flow,
    () => {
      settle();
      // The story grew, or shrank, before anybody looked around.
      if (looked && !camera.steered) camera.show(bounds(), READABLE);
    },
  );

  // The room it takes

  const bounds = computed((): Box => {
    const { parts, card } = props.flow;
    const [left, top] = [Math.min(...parts.map((part) => part.x)), Math.min(...parts.map((part) => part.y))];
    const right = Math.max(...parts.map((part) => part.x)) + card[0];
    const bottom = Math.max(...parts.map((part) => part.y)) + card[1];
    return { x: left, y: top, width: right - left, height: bottom - top };
  });
  const boxOf = (part: Part): Box => ({ x: part.x, y: part.y, width: props.flow.card[0], height: props.flow.card[1] });
  /** Where the caret is in the script. */
  const here = (): Part | undefined => {
    const caret = studio.caret();
    const file = caret?.file ?? studio.scene();
    const parts = props.flow.parts.filter((part) => part.file === file);
    const line = caret?.at.line ?? 0;
    return parts.filter((part) => part.line <= line).at(-1) ?? parts[0];
  };
  const choose = (part: Part) => {
    chosen.set(part.id);
    camera.reveal(boxOf(part));
  };
  const look = () => {
    if (!props.shown || camera.view.width === 0) return;
    const part = here();
    if (!looked) camera.show(bounds(), READABLE, false);
    looked = true;
    if (part) choose(part);
  };
  follow(
    () => props.shown,
    () => queueMicrotask(look),
  );
  props.ref({
    zoomBy: (factor) => camera.zoomBy(factor),
    fit: () => camera.show(bounds()),
    choose: (id) => {
      const part = props.flow.parts.find((part) => part.id === id);
      if (part) choose(part);
      cards.get(id)?.focus();
    },
    level: camera.level,
  });

  // Going around

  const cards = new Map<string, ViewRef>();
  const open = (file: string, line: number) => studio.go(file, { line, column: 0 });
  /** The nearest part in a direction. */
  const beside = (from: Part, dx: number, dy: number): Part | undefined => {
    const far = (part: Part) => {
      const [x, y] = [part.x - from.x, part.y - from.y];
      const along = x * dx + y * dy;
      const aside = Math.abs(x * dy) + Math.abs(y * dx);
      return along > 0 ? along + aside * 2 : Infinity;
    };
    const nearest = props.flow.parts.filter((part) => far(part) < Infinity).sort((a, b) => far(a) - far(b));
    return nearest[0];
  };
  const place = (part: Part, x: number, y: number) => {
    put = part.id;
    studio.arrange({ ...props.flow.moved, [part.id]: [Math.round(x), Math.round(y)] });
  };
  const keys = (part: Part, event: KeyEvent) => {
    const ways: { [key: string]: [number, number] } = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    };
    const way = ways[event.key];
    if (way === undefined) return;
    if (event.modifiers.alt) {
      place(part, part.x + way[0] * NUDGE, part.y + way[1] * NUDGE);
      return;
    }
    const next = beside(part, ...way);
    if (next) cards.get(next.id)?.focus();
  };

  // The lines

  let canvas: CanvasRenderingContext2D | undefined;
  /** The line at a point of the view. */
  const lineAt = (point: Point): Link | undefined => {
    const { x, y } = camera.world(point);
    const { width, height } = bounds();
    // Nothing is out there.
    if (canvas === undefined || Math.hypot(width, height) === 0) return undefined;
    const found = links().filter(({ key }) => canvas!.isPointInStroke(paths().get(key)!, x, y));
    return found[0];
  };
  const draw = (cx: CanvasRenderingContext2D, { width, height }: { width: number; height: number }) => {
    canvas = cx;
    // The ground: dots, drawn as dashed lines, that move with the board.
    let step = DOTS * camera.level();
    while (step < 16) step *= 2;
    cx.save();
    cx.translate(camera.x.mod(step), camera.y.mod(step));
    cx.strokeStyle = token("border");
    cx.lineWidth = 1.5;
    cx.setLineDash([1.5, step - 1.5]);
    cx.beginPath();
    for (let y = -step; y < height + step; y += step) {
      cx.moveTo(-step, y);
      cx.lineTo(width + step, y);
    }
    cx.stroke();
    cx.restore();

    cx.save();
    cx.translate(camera.x, camera.y);
    cx.scale(camera.zoom, camera.zoom);
    const near = (link: Link) => [link.key, link.from.id, link.to.id].includes(chosen() ?? "") || hovered() === link.key;
    // What is chosen lies above the rest.
    for (const link of [...links()].sort((a, b) => Number(near(a)) - Number(near(b)))) {
      const line = lines().get(link.key)!;
      const [first, last] = [shift(link.from.id), shift(link.to.id)];
      const color = token(near(link) ? "accent" : "faint");
      cx.strokeStyle = color;
      cx.fillStyle = color;
      cx.lineWidth = near(link) ? 2 : 1.25;
      // Where nothing but a condition leads, the line is dashed.
      cx.setLineDash(link.ways.every((way) => way.conditions.length > 0) ? [5, 4] : []);
      cx.beginPath();
      trace(cx, line, first, last);
      cx.stroke();
      cx.setLineDash([]);
      cx.beginPath();
      head(cx, line, last);
      cx.fill();
    }
    cx.restore();
    cx.lineWidth = REACH;
  };
  const origin = (value: AnimatedValue, from: () => number) => value.add(camera.zoom.mul(from()));
  return (
    <View
      class="flex-1 overflow-hidden bg-panel"
      onLayout={({ bounds }) => {
        // While another workspace is in front it has no size.
        if (bounds.size.width === 0) return;
        camera.view = { width: bounds.size.width, height: bounds.size.height };
        if (!looked) look();
      }}
      onWheel={({ delta, deltaMode, modifiers, position }) => {
        const steps = deltaMode === "lines";
        const [dx, dy] = steps ? [delta.x * WHEEL_LINE, delta.y * WHEEL_LINE] : [delta.x, delta.y];
        if (modifiers.control || modifiers.platform) camera.zoomBy(Math.exp(-dy / (steps ? 480 : 120)), position, steps);
        else if (modifiers.shift && dx === 0) camera.scroll(dy, 0, steps);
        else camera.scroll(dx, dy, steps);
      }}
      onPinch={({ delta, position }) => camera.zoomBy(1 + delta, position, false)}
    >
      <Canvas
        testID="flow"
        class={`absolute inset-0 ${hovered() === null ? "cursor-grab active:cursor-grabbing" : "cursor-pointer"}`}
        pan={{ x: camera.x, y: camera.y }}
        onPanEnd={({ value }) => camera.dropped(value ?? {})}
        onMouseMove={({ position, pressedButton }) => hovered.set(pressedButton === null ? (lineAt(position)?.key ?? null) : null)}
        onMouseLeave={() => hovered.set(null)}
        onPress={({ position, clickCount }) => {
          const link = lineAt(position);
          chosen.set(link?.key ?? null);
          if (link && clickCount > 1) open(link.from.file, link.ways[0]!.line);
        }}
        draw={draw}
      />
      <View
        class="absolute top-0 left-0"
        style={{
          pointerEvents: "box-none",
          width: bounds().width,
          height: bounds().height,
          transformOrigin: "top left",
          transform: [
            { translateX: origin(camera.x, () => bounds().x) },
            { translateY: origin(camera.y, () => bounds().y) },
            { scale: camera.zoom },
          ],
        }}
      >
        <Each of={links().filter((link) => link.ways.some(wordsOf))} key={(link) => link.key}>
          {(link) => (
            <Words
              link={link()}
              line={lines().get(link().key)!}
              origin={bounds()}
              shifts={[shift(link().from.id), shift(link().to.id)]}
              chosen={chosen() === link().key}
              onChoose={() => chosen.set(link().key)}
              onOpen={(way) => open(link().from.file, way.line)}
            />
          )}
        </Each>
        <Each of={props.flow.parts} key={(part) => part.id}>
          {(part, index) => (
            <Card
              part={part()}
              flow={props.flow}
              missing={missingFrom(props.flow, index())}
              origin={bounds()}
              chosen={chosen() === part().id}
              held={held() === part().id}
              shift={shift(part().id)}
              drag={{ x: dragX, y: dragY }}
              ref={(card) => cards.set(part().id, card)}
              onHold={() => {
                cards.get(part().id)?.focus();
                dragX.set(0);
                dragY.set(0);
                held.set(part().id);
                chosen.set(part().id);
              }}
              onPut={(by) => {
                const zoom = camera.level();
                place(part(), part().x + by.x / zoom, part().y + by.y / zoom);
                held.set(null);
              }}
              onChoose={() => choose(part())}
              // Not every system gives a pressed button the keys.
              onPress={() => {
                cards.get(part().id)?.focus();
                choose(part());
              }}
              onOpen={() => open(part().file, part().line)}
              onGo={(id) => cards.get(id)?.focus()}
              onKey={(event) => keys(part(), event)}
            />
          )}
        </Each>
      </View>
    </View>
  );
}

const TONES = {
  bad: { text: "text-destructive", border: "border-destructive/60" },
  odd: { text: "text-warning", border: "border-warning/60" },
  end: { text: "text-muted-foreground", border: "border-border" },
} as const;

interface CardProps {
  part: Part;
  flow: Flow;
  missing: readonly string[];
  origin: Point;
  chosen: boolean;
  held: boolean;
  shift: Shift | undefined;
  drag: { x: AnimatedValue; y: AnimatedValue };
  ref: (card: ViewRef) => void;
  onHold: () => void;
  onPut: (by: Point) => void;
  onChoose: () => void;
  onPress: () => void;
  onOpen: () => void;
  onGo: (part: string) => void;
  onKey: (event: KeyEvent) => void;
}

function Card(props: CardProps): JSX.Element {
  const mark = () => partMark(props.part, props.missing);
  const next = () => {
    const from = props.flow.parts.indexOf(props.part);
    const to = props.flow.ways.filter((way) => way.from === from && way.to !== null).map((way) => props.flow.parts[way.to!]!);
    return [...new Set(to)];
  };
  const icon = (): { name: IconName; class: string } => {
    if (props.part.entry) return { name: "play", class: "tint-accent" };
    if (mark()?.tone === "bad" || mark()?.tone === "odd") return { name: "warning", class: mark()!.tone === "bad" ? "tint-destructive" : "tint-warning" };
    return props.part.endings.length > 0 ? { name: "flag", class: "tint-success" } : { name: "label", class: "tint-faint" };
  };
  const label = () =>
    [
      props.part.title,
      props.part.scene,
      counted(props.part.beats, "line"),
      props.part.entry && "the story starts here",
      mark()?.words,
      next().length > 0 && `leads to ${next().map((part) => part.title).join(", ")}`,
    ]
      .filter(Boolean)
      .join(", ");
  const commands = (): Commands => [
    { label: "Open in the script", icon: "speech", keys: "Enter", run: props.onOpen },
    ...(next().length > 0 ? [null] : []),
    ...next().map((part) => ({ label: `Go on to ${part.title}`, icon: "jump" as const, run: () => props.onGo(part.id) })),
  ];
  const by = (shift: Shift | undefined, axis: "x" | "y"): AnimatedNode | number => shift?.[axis] ?? 0;
  return (
    <View
      class={`absolute ${props.held ? "z-10" : ""}`}
      style={{
        left: props.part.x - props.origin.x,
        top: props.part.y - props.origin.y,
        width: props.flow.card[0],
        height: props.flow.card[1],
        translate: [by(props.shift, "x"), by(props.shift, "y")],
      }}
    >
      <ContextMenu commands={commands()} class="flex-1">
        <View
          focusable
          role="button"
          ref={props.ref}
          accessibilityLabel={label()}
          accessibilityHint="Enter opens it in the script, the arrow keys go to its neighbours, with Alt they move it"
          pan={props.drag}
          onPanStart={props.onHold}
          onPanEnd={({ value }) => props.onPut({ x: value?.x ?? 0, y: value?.y ?? 0 })}
          onFocus={props.onChoose}
          onPress={({ clickCount }) => (clickCount === 1 ? props.onPress() : props.onOpen())}
          onKeyDown={props.onKey}
          class={`flex-1 justify-center gap-1 rounded-(--radius-card) border bg-card px-3 transition-[background-color,border-color,box-shadow] duration-120 hover:bg-muted ${
            props.chosen ? "border-accent" : (TONES[mark()?.tone ?? "end"].border)
          } ${props.held ? "cursor-grabbing shadow-lg" : "cursor-pointer shadow-xs"} ${props.part.reachable ? "" : "border-dashed"} ${RING}`}
        >
          <View class="flex-row items-center gap-2">
            <Icon name={icon().name} size="sm" class={icon().class} />
            <Text class="truncate flex-1 text-sm font-medium text-foreground">{props.part.title}</Text>
            <Text class="text-xs text-faint tabular-nums">{props.part.beats}</Text>
          </View>
          <Text class={`truncate text-xs ${mark() ? TONES[mark()!.tone].text : "text-faint"}`}>{mark()?.words ?? props.part.scene}</Text>
        </View>
      </ContextMenu>
    </View>
  );
}

interface WordsProps {
  link: Link;
  line: Line;
  origin: Point;
  /** How the cards at its two ends move. */
  shifts: [Shift | undefined, Shift | undefined];
  chosen: boolean;
  onChoose: () => void;
  onOpen: (way: Way) => void;
}

const WORDS_WIDTH = 144;
const WORDS_ROW = 20;

/** What the reader chooses, or what has to be true, on the line it leads along. */
function Words(props: WordsProps): JSX.Element {
  const rows = () => props.link.ways.filter(wordsOf);
  const at = () => wordsAt(props.line);
  // Between two cards of which one moves, half as far.
  const along = (axis: "x" | "y"): AnimatedNode | number => {
    const [first, last] = props.shifts.map((shift) => shift?.[axis]);
    const half = (value: Shift["x"] | undefined) => (value === undefined ? 0 : typeof value === "number" ? value / 2 : value.mul(0.5));
    const [a, b] = [half(first), half(last)];
    if (typeof a === "number") return typeof b === "number" ? a + b : b.add(a);
    return a.add(b);
  };
  return (
    <View
      class="absolute items-center justify-center"
      style={{
        pointerEvents: "box-none",
        left: at().x - props.origin.x - WORDS_WIDTH / 2,
        top: at().y - props.origin.y - (rows().length * WORDS_ROW) / 2,
        width: WORDS_WIDTH,
        height: rows().length * WORDS_ROW,
        translate: [along("x"), along("y")],
      }}
    >
      <View class={`max-w-full overflow-hidden rounded-(--radius-control) border bg-panel transition-colors duration-120 ${props.chosen ? "border-accent" : "border-border"}`}>
        <Each of={rows()} key={(way) => `${way.line} ${wordsOf(way)}`}>
          {(way) => {
            const conditions = () => way().conditions.join(" and ");
            return (
              <View
                focusable
                role="button"
                accessibilityLabel={`${wordsOf(way())}${way().option !== null && conditions() ? `, if ${conditions()}` : ""}, leads to ${props.link.to.title}`}
                accessibilityHint="Enter opens its line in the script"
                onFocus={props.onChoose}
                onPress={({ clickCount }) => (clickCount === 1 ? props.onChoose() : props.onOpen(way()))}
                class={`h-4.5 flex-row items-center gap-1 px-1.5 transition-colors duration-120 hover:bg-hover ${RING}`}
              >
                <If when={conditions() !== ""}>
                  <Icon name="variable" size="sm" class="tint-accent" />
                </If>
                <Text class="truncate shrink text-xs leading-4 text-muted-foreground">{wordsOf(way())}</Text>
                <Tooltip label={way().option !== null && conditions() ? `${way().option}, only if ${conditions()}` : (wordsOf(way()) ?? "")} />
              </View>
            );
          }}
        </Each>
      </View>
    </View>
  );
}
