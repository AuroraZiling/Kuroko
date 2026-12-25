// Where the parts of the screens are: `layout` of a theme, in a frame of any
// shape. All of it is in interface points.

import { context, type JSX } from "nsh";

import { rightToLeft } from "./language";
import type { Anchor, PartLayout, PartName, ThemeInfo } from "./runtime/protocol";
import type { Rect } from "./stage/StageRenderer";
import type { Frame } from "./ui/frame";

export type Side = "start" | "center" | "end";

/** What a part keeps to, from left to right and from the top down. */
export interface Keeps {
  x: Side;
  y: Side;
}

export interface Room {
  width: number;
  height: number;
  /** How far down it begins, for a part that has something above itself. */
  top?: number;
}

/** Where every part is by itself, how far it keeps from an edge it is put to, and what it leaves free at both sides. */
const USUAL: Readonly<Record<PartName, { anchor: Anchor; apart: readonly [number, number]; width: number; clear?: number }>> = {
  title: { anchor: "top-left", apart: [72, 72], width: 760 },
  title_menu: { anchor: "bottom-left", apart: [72, 56], width: 256 },
  dialogue: { anchor: "bottom", apart: [60, 20], width: 1160, clear: 60 },
  nameplate: { anchor: "top-left", apart: [24, 0], width: 0 },
  choices: { anchor: "center", apart: [60, 24], width: 640, clear: 24 },
  menu: { anchor: "left", apart: [0, 0], width: 224 },
};

/** What a part keeps clear of in a narrow window, and of an edge it is not put to. */
const EDGE = 12;
/** The width that layouts are made in. */
const MADE = 1280;

export function keepsOf(anchor: Anchor): Keeps {
  const x = anchor.endsWith("left") ? "start" : anchor.endsWith("right") ? "end" : "center";
  const y = anchor.startsWith("top") ? "start" : anchor.startsWith("bottom") ? "end" : "center";
  return { x, y };
}

export function anchorOf({ x, y }: Keeps): Anchor {
  const across = x === "start" ? "left" : x === "end" ? "right" : "";
  if (y === "center") return across === "" ? "center" : across;
  const down = y === "start" ? "top" : "bottom";
  return across === "" ? down : `${down}-${across}`;
}

/** A part with nothing left open: what the theme does not say is as the player has it by itself. */
export function wholePart(theme: ThemeInfo, name: PartName): Required<PartLayout> {
  const { anchor: own, apart, width } = USUAL[name];
  const given = theme.layout[name];
  const usual = name === "dialogue" ? (theme.dialogue_position === "center" ? "center" : theme.dialogue_position) : own;
  const anchor = given?.anchor ?? usual;
  const { x, y } = keepsOf(anchor);
  return {
    anchor,
    offset: given?.offset ?? [x === "center" ? 0 : apart[0], y === "center" ? 0 : apart[1]],
    width: given?.width ?? (name === "dialogue" ? theme.dialogue_width_px : width),
  };
}

/** Where a part is in a room: what it keeps to, how far from it, and how wide it is at most. */
export interface Spot extends Keeps {
  dx: number;
  dy: number;
  width: number;
}

/**
 * The place of a part in a room of this shape. In a narrow one the distances to the sides shrink with it, and what is
 * in the middle stays there.
 */
export function spotOf(theme: ThemeInfo, name: PartName, frame: Pick<Frame, "compact">, room: Room): Spot {
  const { anchor, offset, width: wanted } = wholePart(theme, name);
  const keeps = keepsOf(anchor);
  const mirrored = rightToLeft() && (name === "title" || name === "title_menu");
  // Beside a box there is no room in a narrow window: the options are in its middle.
  if (frame.compact && name === "choices") return { x: "center", y: keeps.y, dx: 0, dy: keeps.y === "center" ? 0 : offset[1], width: Math.max(0, Math.min(Math.max(wanted, 480), room.width - 4 * EDGE)) };
  const x: Side = mirrored && keeps.x !== "center" ? (keeps.x === "start" ? "end" : "start") : keeps.x;
  let [dx, dy] = offset;
  if (mirrored && x === "center") dx = -dx;
  if (frame.compact) {
    const part = Math.min(1, room.width / MADE);
    dx = x === "center" ? 0 : Math.max(EDGE, dx * part);
    if (keeps.y === "center") dy *= part;
  }
  if (x === "center") {
    const clear = (theme.layout[name] === undefined ? USUAL[name].clear : undefined) ?? EDGE;
    const width = Math.max(0, Math.min(wanted, room.width - 2 * clear));
    const free = (room.width - width) / 2;
    return { x, y: keeps.y, dx: Math.max(-free, Math.min(free, dx)), dy, width };
  }
  // One that is wider than the room gives up what it asks for at its edge before it leaves the window.
  return { x, y: keeps.y, dx, dy, width: Math.max(80, Math.min(wanted, room.width - Math.max(dx, 0) - EDGE)) };
}

const ALONG = { start: "flex-start", center: "center", end: "flex-end" } as const;

/** Has a view that fills the room lay the part it holds at its spot. */
export function layAt({ x, y, dx, dy }: Spot) {
  return {
    alignItems: ALONG[x],
    justifyContent: ALONG[y],
    paddingLeft: x === "start" ? Math.max(0, dx) : 0,
    paddingRight: x === "end" ? Math.max(0, dx) : 0,
    paddingTop: y === "start" ? Math.max(0, dy) : 0,
    paddingBottom: y === "end" ? Math.max(0, dy) : 0,
    // What is moved from the middle, or over an edge.
    transform: [
      { translateX: x === "center" ? dx : x === "start" ? Math.min(0, dx) : -Math.min(0, dx) },
      { translateY: y === "center" ? dy : y === "start" ? Math.min(0, dy) : -Math.min(0, dy) },
    ],
  };
}

/** From where to where a part goes across a room. */
export function spanOf({ x, dx, width }: Spot, room: number): readonly [from: number, to: number] {
  const from = x === "start" ? dx : x === "end" ? room - dx - width : (room - width) / 2 + dx;
  return [from, from + width];
}

/** Where a part of this size is in a room. */
export function rectOf(spot: Spot, size: { width: number; height: number }, room: Room): Rect {
  const top = room.top ?? 0;
  const { height } = size;
  const y = spot.y === "start" ? top + spot.dy : spot.y === "end" ? room.height - spot.dy - height : (top + room.height - height) / 2 + spot.dy;
  return { x: spanOf({ ...spot, width: size.width }, room.width)[0], y, ...size };
}

/** How near the middle something is that is meant to be in it. */
const NEAR = 10;

/** The other way around: what a part that somebody put there keeps to, and how far from it. `exactly` there, or nearly. */
export function keptAt({ x, y, width, height }: Rect, room: Room, exactly = false): Required<Pick<PartLayout, "anchor" | "offset">> {
  const top = room.top ?? 0;
  const along = (before: number, after: number, middle: number): [Side, number] => {
    if (Math.abs(middle) <= (exactly ? 0.5 : NEAR)) return ["center", 0];
    // Around the middle third it is meant to be a little beside the middle, in a window of any size.
    if (Math.abs(middle) < (before + after) / 6) return ["center", Math.round(middle)];
    return before < after ? ["start", Math.round(before)] : ["end", Math.round(after)];
  };
  const [across, dx] = along(x, room.width - x - width, x + width / 2 - room.width / 2);
  const [down, dy] = along(y - top, room.height - y - height, y + height / 2 - (top + room.height) / 2);
  return { anchor: anchorOf({ x: across, y: down }), offset: [dx, dy] };
}

/** Whether two parts are beside each other. */
export const beside = (a: readonly [number, number], b: readonly [number, number]): boolean => a[1] <= b[0] || b[1] <= a[0];

/** Lets whoever makes the game move the parts: what is drawn over one, and the room it is in. */
export interface Arranging {
  over: (part: PartName, room: () => Room) => JSX.Element;
}

export const ArrangeContext = context<Arranging | null>(null);
