// How the ways between the parts of the storyboard are drawn.

import type { CanvasNumber, Path2D } from "nsh";

import type { Flow, Part, Way } from "../native/types";

export interface Point {
  x: number;
  y: number;
}

/** Every way from one part to another: they share a line. */
export interface Link {
  key: string;
  from: Part;
  to: Part;
  ways: Way[];
  /** How far below the middle of the first card it leaves, and of the second it arrives. */
  leaves: number;
  arrives: number;
}

/** Room for the tip of the arrow. */
const TIP = 7;
/** How far apart lines are that share a side of a card, at most. */
const SPREAD = 12;

/** Whether a line goes from the right side of a card to the left one of the other. */
const leadsOn = (from: Part, to: Part, width: number) => to.x >= from.x + width + 24;

/** The ways of `flow`, those between the same two parts as one. */
export function linksOf(flow: Flow): Link[] {
  const [width, height] = flow.card;
  const links = new Map<string, Link>();
  for (const way of flow.ways) {
    if (way.to === null) continue;
    const [from, to] = [flow.parts[way.from]!, flow.parts[way.to]!];
    const key = `${from.id} ${to.id}`;
    const link = links.get(key) ?? { key, from, to, ways: [], leaves: 0, arrives: 0 };
    link.ways.push(way);
    links.set(key, link);
  }
  const all = [...links.values()];
  const on = all.filter(({ from, to }) => leadsOn(from, to, width));
  // Lines of one side spread out in the order of where they go, so that they do not cross there.
  const spread = (side: "from" | "to", other: "from" | "to", place: "leaves" | "arrives") => {
    for (const part of flow.parts) {
      const lines = on.filter((link) => link[side] === part);
      const toward = (link: Link) => {
        const over = side === "from" ? link.ways[0]!.over[0] : link.ways[0]!.over.at(-1);
        return over?.[1] ?? link[other].y;
      };
      lines.sort((a, b) => toward(a) - toward(b));
      const step = Math.min(SPREAD, (height - 20) / Math.max(1, lines.length));
      lines.forEach((link, index) => (link[place] = (index - (lines.length - 1) / 2) * step));
    }
  };
  spread("from", "to", "leaves");
  spread("to", "from", "arrives");
  return all;
}

type Bend = readonly [x1: number, y1: number, x2: number, y2: number, x: number, y: number];

/** A line, piece by piece. The first point moves with the first card, the last bend's end with the second. */
export interface Line {
  start: Point;
  bends: Bend[];
  /** Where the arrow points. */
  tip: "right" | "left" | "up";
}

export function lineOf(link: Link, [width, height]: Flow["card"]): Line {
  const { from, to } = link;
  if (leadsOn(from, to, width)) {
    const start = { x: from.x + width, y: from.y + height / 2 + link.leaves };
    const end = { x: to.x - TIP, y: to.y + height / 2 + link.arrives };
    // It passes a column beside the cards there.
    const over = link.ways[0]!.over.flatMap(([x, y]) => [
      { x: x - width / 2, y },
      { x: x + width / 2, y },
    ]);
    const points = [start, ...over, end];
    const bends = points.slice(1).map((point, index): Bend => {
      const before = points[index]!;
      const reach = (point.x - before.x) / 2;
      return [before.x + reach, before.y, point.x - reach, point.y, point.x, point.y];
    });
    return { start, bends, tip: "right" };
  }
  if (Math.abs(to.x - from.x) < width) {
    // Above, below, or itself: around the right side.
    const itself = from === to;
    const start = { x: from.x + width, y: from.y + height / 2 - (itself ? 12 : 0) };
    const end = { x: to.x + width + TIP, y: to.y + height / 2 + (itself ? 12 : 0) };
    const reach = Math.max(start.x, end.x) + 56;
    return { start, bends: [[reach, start.y, reach, end.y, end.x, end.y]], tip: "left" };
  }
  // Back: below both.
  const start = { x: from.x + width / 2, y: from.y + height };
  const end = { x: to.x + width / 2, y: to.y + height + TIP };
  const depth = Math.max(start.y, end.y) + 56 + Math.min(200, Math.abs(end.x - start.x) * 0.12);
  return { start, bends: [[start.x, depth, end.x, depth, end.x, end.y]], tip: "up" };
}

/** Where the words of a line stand: in the middle of its first bend. */
export function wordsAt({ start, bends }: Line): Point {
  const [x1, y1, x2, y2, x, y] = bends[0]!;
  const middle = (a: number, b: number, c: number, d: number) => (a + 3 * b + 3 * c + d) / 8;
  return { x: middle(start.x, x1, x2, x), y: middle(start.y, y1, y2, y) };
}

/** How far a card is from where it belongs, while it moves. */
export interface Shift {
  x: CanvasNumber;
  y: CanvasNumber;
}

const plus = (shift: CanvasNumber | undefined, by: number): CanvasNumber =>
  shift === undefined ? by : typeof shift === "number" ? shift + by : shift.add(by);

/** Draws a line into a path or a canvas. What belongs to a card that moves moves along. */
export function trace(path: Pick<Path2D, "moveTo" | "bezierCurveTo">, line: Line, first?: Shift, last?: Shift): void {
  path.moveTo(plus(first?.x, line.start.x), plus(first?.y, line.start.y));
  line.bends.forEach(([x1, y1, x2, y2, x, y], index) => {
    const a = index === 0 ? first : undefined;
    const b = index === line.bends.length - 1 ? last : undefined;
    path.bezierCurveTo(plus(a?.x, x1), plus(a?.y, y1), plus(b?.x, x2), plus(b?.y, y2), plus(b?.x, x), plus(b?.y, y));
  });
}

/** Draws the arrow's head. */
export function head(path: Pick<Path2D, "moveTo" | "lineTo" | "closePath">, line: Line, last?: Shift): void {
  const [, , , , x, y] = line.bends.at(-1)!;
  // From the tip back along the line, and to its sides.
  const [ax, ay] = { right: [1, 0], left: [-1, 0], up: [0, -1] }[line.tip] as [number, number];
  const at = (along: number, aside: number): [CanvasNumber, CanvasNumber] => [
    plus(last?.x, x + ax * along + ay * aside),
    plus(last?.y, y + ay * along + ax * aside),
  ];
  path.moveTo(...at(TIP, 0));
  path.lineTo(...at(-2, 4.5));
  path.lineTo(...at(-2, -4.5));
  path.closePath();
}
