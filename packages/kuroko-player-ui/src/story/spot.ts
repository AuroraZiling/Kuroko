// Where a bubble stands beside who speaks. All of it is in interface points.

import type { StageSnapshot } from "../runtime/protocol";
import { Lens, type Size } from "../stage/lens";
import { SPRITE_HEIGHT } from "../stage/Sprite";
import type { Rect } from "../stage/StageRenderer";

/** Where on the screen the mouth of somebody on the stage is, and how far their head reaches from there to each side. */
export interface Spot {
  x: number;
  y: number;
  head: number;
}

/** The side of a bubble its tail is at, which is where the speaker is. */
export type Tail = "left" | "right" | "top";

export interface Place {
  /** The bubble's left and top edge. */
  x: number;
  y: number;
  /** How far down its side, or along its top, the tail is. */
  tail: number;
}

/** Half as wide as a head is, against the height of its sprite. */
const HEAD = 0.105;
/** How far a tail reaches out of its bubble, and how wide it is there. */
export const TAIL = { length: 12, width: 20 } as const;
/** The least free room beside somebody that a bubble goes into; with less it goes under their face. */
const LEAST = 260;
/** How far below the top of its bubble a tail is, if nothing is in the way. */
const DOWN = 40;
/** What a tail keeps clear of a corner. */
const CORNER = 14;

/** `to` within the two, or between them where there is no room. */
const within = (to: number, least: number, most: number) => (least > most ? (least + most) / 2 : Math.min(most, Math.max(least, to)));

/**
 * Where the camera shows `point` of the sprite of `who`, from 0 at its left and top to 1. `aspect` is the width of the
 * sprite's picture over its height; `stage` is where the stage lies, and `view` how much around its middle the backdrop
 * fills. `null` for who is not on it.
 */
export function spotOf(
  snapshot: StageSnapshot,
  who: string,
  point: readonly [number, number],
  aspect: number,
  stage: Rect,
  view: Size = stage,
): Spot | null {
  const sprite = snapshot.characters.find(({ id }) => id === who);
  if (sprite === undefined) return null;
  const lens = new Lens(snapshot, stage, view);
  const height = stage.height * SPRITE_HEIGHT * sprite.scale;
  const across = sprite.flip ? 1 - point[0] : point[0];
  const seen = lens.seen({
    x: sprite.x + ((across - sprite.anchor_x) * height * aspect) / stage.width,
    y: sprite.y + ((point[1] - sprite.anchor_y) * height) / stage.height,
  });
  const [left, top] = [stage.x + (stage.width - view.width) / 2, stage.y + (stage.height - view.height) / 2];
  return { x: left + seen.x, y: top + seen.y, head: height * HEAD * lens.zoom };
}

/** At which side of the bubble the speaker is, and how wide it may be there. `area` is where bubbles may stand. */
export function sideOf(spot: Spot, others: readonly Spot[], area: Rect): { tail: Tail; room: number } {
  const apart = spot.head + TAIL.length;
  const room = { left: area.x + area.width - spot.x - apart, right: spot.x - apart - area.x };
  /** As much of that as covers nobody else's face. */
  const free = (tail: "left" | "right") => {
    const toward = tail === "left" ? 1 : -1;
    const beside = others.map((other) => ({ far: (other.x - spot.x) * toward, head: other.head }));
    return Math.min(room[tail], ...beside.filter(({ far }) => far > 0).map(({ far, head }) => far - head - apart));
  };
  const [left, right] = [free("left"), free("right")];
  if (Math.max(left, right) < LEAST) return { tail: "top", room: area.width };
  return left >= right ? { tail: "left", room: left } : { tail: "right", room: right };
}

/** Where a bubble of `size` stands with its tail at that side: as near to the speaker as `area` lets it. */
export function placeOfBubble(spot: Spot, tail: Tail, size: { width: number; height: number }, area: Rect): Place {
  const [right, foot] = [area.x + area.width - size.width, area.y + area.height - size.height];
  const clear = CORNER + TAIL.width / 2;
  if (tail === "top") {
    const x = within(spot.x - size.width / 2, area.x, right);
    const y = within(spot.y + spot.head + TAIL.length, area.y, foot);
    return { x, y, tail: within(spot.x - x, clear, size.width - clear) };
  }
  const apart = spot.head + TAIL.length;
  const x = within(tail === "left" ? spot.x + apart : spot.x - apart - size.width, area.x, right);
  const y = within(spot.y - Math.min(DOWN, size.height / 2), area.y, foot);
  return { x, y, tail: within(spot.y - y, clear, size.height - clear) };
}
