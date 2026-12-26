import {
  type AnimatedNode,
  type AnimatedValue,
  Canvas,
  type CanvasRenderingContext2D,
  cleanup,
  computed,
  createAnimatedValue,
  Easing,
  effect,
  inputModality,
  type JSX,
  type KeyEvent,
  keymap,
  Path2D,
  reduceMotion,
  signal,
  Text,
  token,
  untracked,
  View,
  type ViewRef,
} from "nsh";
import {
  ARROWS,
  boundsOf,
  type Box,
  Camera,
  follow,
  head,
  type Line,
  lineOf,
  type Link as Joined,
  linksOf,
  nearest,
  type Point,
  type Shift,
  trace,
  wordsAt,
} from "kuroko-player-ui";

import type { Flow, Json, Part, Way } from "../native/types";
import { whenWords } from "../script/conditions";
import type { Caret, Studio } from "../studio";
import { Icon, RING, Tooltip } from "../ui";
import { phrases } from "../wording";
import { t } from "../words";
import { Card, missingFrom } from "./Card";
import { Badge, Route } from "./Route";

type Link = Joined<Part, Way>;

/** How far the dots of the ground are apart. */
const DOTS = 24;
/** How near to a line the pointer has to be. */
const REACH = 14;
/** The zoom below which small text cannot be read: cards show their picture and a large title then. */
const FAR = 0.7;
/** The zoom at which the large title can still be read. */
const READABLE = 0.45;
const NUDGE = 8;
/** What the way of a part takes of the right side, with the room around it. */
const ROUTE = 304 + 12;
/** How long a second press may take to come, in milliseconds. */
const SECOND_PRESS = 240;
/** As long as a card needs to hear that it has the keyboard. */
const RETURN = 120;
/** What the bars over the map take of its upper and its lower side. */
const BARS = { top: 40, right: 0, bottom: 36 };
const ONE = createAnimatedValue(1);

/** What a way says: the words of its option, else what has to be true. */
function wordsOf(way: Way): string | null {
  if (way.option !== null) return way.option;
  const condition = way.conditions.length > 0 ? conditionsOf(way) : null;
  return way.kind === "call" ? phrases([t("and back"), condition]) : condition;
}

const conditionsOf = (way: Way) => phrases(way.conditions.map(whenWords));

/** What else is to know about a way than its words. */
function moreOf(way: Way): string {
  const known = way.option !== null;
  return phrases([known && way.kind === "call" && t("and back"), known && conditionsOf(way)]);
}

export interface GraphRef {
  zoomBy: (factor: number) => void;
  /** Shows the whole story. */
  fit: () => void;
  /** Shows a part that is looked for with its way. The keyboard stays where it is. */
  go: (id: string) => void;
  /** Moves as far as it takes to see all of these parts, or the first of them. */
  reveal: (ids: readonly string[]) => void;
  /** Brings the part into the middle where the caret is in the script. */
  center: () => void;
  level: () => number;
}

export interface GraphProps {
  studio: Studio;
  flow: Flow;
  /** Somebody looks at it. */
  shown: boolean;
  /** The parts that are looked for, by `Part.id`; `null` while nothing is. */
  found: ReadonlySet<string> | null;
  /** Makes one card of the scene in a file, or shows its parts again. */
  onFold: (file: string) => void;
  /** Plays the game from a line. */
  onPlay: (from: Caret) => void;
  ref: (graph: GraphRef) => void;
}

/** The parts of the story as cards on a board without edges, and the ways between them. */
export function Graph(props: GraphProps): JSX.Element {
  const { studio } = props;
  const camera = new Camera();
  camera.covered = BARS;
  const far = computed(() => camera.level() < FAR);
  const links = computed(() => linksOf(props.flow, (part) => part.id));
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
  /** The part whose way is told beside the map. Only who chooses one asks for it: the caret does not. */
  const picked = signal<string | null>(null);
  const route = (): Part | null => props.flow.parts.find((part) => part.id === picked()) ?? null;
  /** The lines out of that part, in the order of the script. */
  const out = computed(() => links().filter((link) => link.from.id === picked()));

  /** It was shown to somebody. */
  let looked = false;
  // Where it was looked at from when the game was open last.
  const last = studio.memory.recall<ReturnType<Camera["place"]>>("camera");
  camera.moved = () => studio.memory.touch();
  cleanup(studio.memory.attend("camera", () => (looked ? camera.place() : last) as Json));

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

  const bounds = computed((): Box => boundsOf(props.flow));
  const boxOf = (part: Part): Box => ({ x: part.x, y: part.y, width: props.flow.card[0], height: props.flow.card[1] });
  /** Where the caret is in the script. */
  const here = (): Part | undefined => {
    const caret = studio.caret();
    const file = caret?.file ?? studio.scene();
    const parts = props.flow.parts.filter((part) => part.file === file);
    const line = caret?.at.line ?? 0;
    return parts.filter((part) => part.line <= line).at(-1) ?? parts[0];
  };
  /** Marks a part, and shows it. */
  const choose = (part: Part) => {
    chosen.set(part.id);
    camera.reveal(boxOf(part));
  };
  /** Brings parts into view: all of them if there is room, or else the first and what fits beside it. */
  const bring = (parts: readonly Part[]) => {
    const boxes = parts.map(boxOf);
    if (boxes.length === 0) return;
    const [x, y] = [Math.min(...boxes.map((box) => box.x)), Math.min(...boxes.map((box) => box.y))];
    const all: Box = {
      x,
      y,
      width: Math.max(...boxes.map((box) => box.x + box.width)) - x,
      height: Math.max(...boxes.map((box) => box.y + box.height)) - y,
    };
    camera.reveal(all);
    if (!camera.holds(all)) camera.reveal(boxes[0]!);
  };
  let settling: ReturnType<typeof setTimeout> | undefined;
  /** Somebody chose a part: its way is told, and what it leads to comes into view with it. */
  const pick = (part: Part) => {
    clearTimeout(settling);
    picked.set(part.id);
    chosen.set(part.id);
    camera.covered = { ...BARS, right: ROUTE };
    bring([part, ...out().map(({ to }) => to)]);
  };
  /** The pointer chose a part, or a line of it. A second press opens it, so nothing moves before there can be none. */
  const press = (part: Part, key = part.id) => {
    // A menu that closes gives the keyboard back to a card that may be gone by then.
    if (!props.flow.parts.some(({ id }) => id === part.id)) return;
    clearTimeout(settling);
    chosen.set(key);
    settling = setTimeout(() => {
      settling = undefined;
      const still = props.flow.parts.find(({ id }) => id === part.id);
      if (!still) return;
      pick(still);
      chosen.set(key);
    }, SECOND_PRESS);
  };
  cleanup(() => clearTimeout(settling));
  const leave = () => {
    clearTimeout(settling);
    picked.set(null);
    camera.covered = BARS;
  };
  /** The keyboard comes back to a card whose way was just closed: that asks for nothing. */
  let returning = false;
  const back = (id: string) => {
    returning = true;
    cards.get(id)?.focus();
    setTimeout(() => {
      returning = false;
    }, RETURN);
  };
  /** The part whose way is told, and those at the other ends of its lines. */
  const beside = computed(() => {
    const ends = links().filter((link) => link.from.id === picked() || link.to.id === picked());
    return new Set(ends.flatMap(({ from, to }) => [from.id, to.id]));
  });
  /** Where the writer is can always be read, whatever is looked for. */
  const current = computed(() => here()?.id);
  const faded = (part: Part) => props.found !== null && !props.found.has(part.id) && !beside().has(part.id) && part.id !== current();
  // It is gone from the story, or its scene is one card now.
  follow(route, () => {
    if (picked() !== null && route() === null) leave();
  });
  /** Where the caret was when the map was left, and whether nobody looked at it since. */
  let [left, away]: [Caret | null, boolean] = [null, false];
  const moved = () => {
    const now = studio.caret();
    return now?.file !== left?.file || now?.at.line !== left?.at.line || now?.at.column !== left?.at.column;
  };
  /** Somebody comes to the map: it shows where they are in the script, or what they looked at when they left it. */
  const look = () => {
    if (!props.shown || camera.view.width === 0) return;
    if (!looked) {
      looked = true;
      if ([last?.x, last?.y, last?.zoom].every(Number.isFinite)) {
        camera.comeBack(last as ReturnType<Camera["place"]>);
        const part = here();
        if (part) chosen.set(part.id);
        // The story may stand somewhere else by now.
        if (props.flow.parts.some((part) => camera.sees(boxOf(part)))) return;
        camera.steered = false;
      }
      camera.show(bounds(), READABLE, false);
    }
    const told = moved() ? null : route();
    if (told !== null) return camera.reveal(boxOf(told));
    leave();
    const part = here();
    if (part) choose(part);
  };
  follow(
    () => props.shown,
    (shown) => {
      if (shown) return queueMicrotask(look);
      [left, away] = [studio.caret(), true];
      // A press that a second one could still have followed chose nothing yet.
      if (settling === undefined) return;
      clearTimeout(settling);
      settling = undefined;
      chosen.set(picked());
    },
  );
  props.ref({
    zoomBy: (factor) => camera.zoomBy(factor),
    fit: () => camera.show(bounds()),
    go: (id) => {
      const part = props.flow.parts.find((part) => part.id === id);
      if (part) pick(part);
    },
    reveal: (ids) => bring(ids.flatMap((id) => props.flow.parts.find((part) => part.id === id) ?? [])),
    center: () => {
      const part = here();
      if (!part) return;
      leave();
      chosen.set(part.id);
      camera.center(boxOf(part));
    },
    level: camera.level,
  });

  // Going around

  const cards = new Map<string, ViewRef>();
  const open = (file: string, line: number) => studio.go(file, { line, column: 0 });
  const place = (part: Part, x: number, y: number) => {
    put = part.id;
    studio.arrange({ ...props.flow.moved, [part.id]: [Math.round(x), Math.round(y)] });
  };
  const keys = (part: Part, event: KeyEvent) => {
    const way = ARROWS[event.key];
    if (way === undefined) return;
    if (event.modifiers.alt) {
      place(part, part.x + way[0] * NUDGE, part.y + way[1] * NUDGE);
      return;
    }
    const next = nearest(props.flow.parts, part, ...way);
    if (next) cards.get(next.id)?.focus();
  };

  /** Somebody chose a line: the way it leaves from is told. */
  const onWay = (link: Link) => press(link.from, link.key);
  effect(() => {
    if (!props.shown || picked() === null) return;
    const close = () => {
      const id = untracked(picked)!;
      leave();
      back(id);
    };
    cleanup(keymap.bind({ escape: close }, { scope: "window", when: "notEditing" }));
  });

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
      cx.globalAlpha = near(link) || !(faded(link.from) || faded(link.to)) ? 1 : 0.3;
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
    cx.globalAlpha = 1;
    cx.restore();
    cx.lineWidth = REACH;
  };
  const origin = (value: AnimatedValue, from: () => number) => value.add(camera.zoom.mul(from()));
  return (
    <View
      class="flex-1 overflow-hidden bg-panel"
      onLayout={({ bounds }) => {
        // While the script is in front it has no size.
        if (bounds.size.width === 0) return;
        const { width, height } = bounds.size;
        const changed = width !== camera.view.width || height !== camera.view.height;
        camera.view = { width, height };
        const part = route();
        // It may be another size than when it was left.
        if (!looked || away) {
          away = false;
          look();
        } else if (changed && part) pick(part);
        else if (changed && props.found) bring(props.flow.parts.filter(({ id }) => props.found!.has(id)));
      }}
      onWheel={(event) => camera.wheel(event)}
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
          if (link) onWay(link);
          else {
            chosen.set(null);
            leave();
          }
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
        <Each of={far() ? [] : links().filter((link) => link.ways.some(wordsOf))} key={(link) => link.key}>
          {(link) => (
            <Words
              link={link()}
              line={lines().get(link().key)!}
              origin={bounds()}
              shifts={[shift(link().from.id), shift(link().to.id)]}
              chosen={chosen() === link().key}
              dim={faded(link().from) || faded(link().to)}
              onChoose={() => onWay(link())}
              onOpen={(way) => open(link().from.file, way.line)}
            />
          )}
        </Each>
        <Each of={props.flow.parts} key={(part) => part.id}>
          {(part, index) => (
            <Card
              studio={studio}
              part={part()}
              flow={props.flow}
              missing={missingFrom(props.flow, index())}
              origin={bounds()}
              far={far()}
              chosen={chosen() === part().id}
              dim={faded(part())}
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
              onChoose={() => {
                if (returning) chosen.set(part().id);
                else if (inputModality() === "pointer") press(part());
                else pick(part());
              }}
              // Not every system gives a pressed button the keys.
              onPress={() => {
                cards.get(part().id)?.focus();
                press(part());
              }}
              onFold={() => props.onFold(part().file)}
              onOpen={() => open(part().file, part().line)}
              onPlay={() => props.onPlay({ file: part().file, at: { line: part().line, column: 0 } })}
              onGo={(id) => cards.get(id)?.focus()}
              onKey={(event) => keys(part(), event)}
            />
          )}
        </Each>
        {/* From afar the lines have no words. Those of the chosen part have a number, as large as ever, and the way beside
            the map says what it is. */}
        <Each of={far() && out().length > 1 ? out() : []} key={(link) => link.key}>
          {(link, index) => {
            const at = () => wordsAt(lines().get(link().key)!);
            return (
              <View
                accessibilityElementsHidden
                class="absolute size-5"
                style={{ pointerEvents: "none", left: at().x - bounds().x - 10, top: at().y - bounds().y - 10, transform: [{ scale: ONE.div(camera.zoom) }] }}
              >
                <Badge number={index() + 1} />
              </View>
            );
          }}
        </Each>
      </View>
      <If when={route()}>
        {(part) => (
          <View class="absolute top-3 right-3 bottom-16" style={{ pointerEvents: "box-none" }}>
            <Route
              flow={props.flow}
              part={part()}
              numbered={(way) => (far() && out().length > 1 && way.to !== null ? out().findIndex(({ ways }) => ways.includes(way)) + 1 : null)}
              onPoint={(way) => hovered.set((way && links().find(({ ways }) => ways.includes(way))?.key) ?? null)}
              onGo={(to) => {
                cards.get(to.id)?.focus();
                pick(to);
              }}
              onWay={(way) => open(part().file, way.line)}
              onOpen={() => open(part().file, part().line)}
              onPlay={() => props.onPlay({ file: part().file, at: { line: part().line, column: 0 } })}
              onFold={() => props.onFold(part().file)}
              onClose={() => {
                const { id } = part();
                leave();
                back(id);
              }}
            />
          </View>
        )}
      </If>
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
  dim: boolean;
  onChoose: () => void;
  onOpen: (way: Way) => void;
}

const WORDS_WIDTH = 152;
/** Two lines of text. */
const WORDS_ROW = 42;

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
      <View class={`max-w-full overflow-hidden rounded-(--radius-control) border bg-panel transition-[border-color,opacity] duration-120 ${props.dim ? "opacity-40" : ""} ${props.chosen ? "border-accent" : "border-border"}`}>
        <Each of={rows()} key={(way) => `${way.line} ${wordsOf(way)}`}>
          {(way) => {
            return (
              <View
                focusable
                role="button"
                accessibilityLabel={phrases([wordsOf(way()), moreOf(way()), t("leads to %{title}", { title: props.link.to.title })])}
                accessibilityHint={t("Enter opens its line in the script")}
                onFocus={props.onChoose}
                onPress={({ clickCount }) => (clickCount === 1 ? props.onChoose() : props.onOpen(way()))}
                class={`flex-row items-center gap-1 px-2 py-0.5 transition-colors duration-120 hover:bg-hover ${RING}`}
              >
                <If when={way().conditions.length > 0}>
                  <Icon name="branch" size="sm" class="tint-accent" />
                </If>
                <If when={way().kind === "call"}>
                  <Icon name="restart" size="sm" class="tint-faint" />
                </If>
                <Text class="line-clamp-2 shrink text-note text-muted-foreground">{wordsOf(way())}</Text>
                <Tooltip label={phrases([wordsOf(way()), moreOf(way())])} />
              </View>
            );
          }}
        </Each>
      </View>
    </View>
  );
}
