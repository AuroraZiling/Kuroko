// Places on the stage, as the script writes them, and where they are seen.

import { Lens, type StageSnapshot, stageRect } from "kuroko-player-ui";

import type { Point } from "../library/hand";
import { w } from "../words";

/** Where the script's named places are, from `far_left` to `far_right`. */
export const PLACES: readonly { name: string; x: number }[] = [
  { name: w("Far left"), x: 0.15 },
  { name: w("Left"), x: 0.25 },
  { name: w("Center left"), x: 0.35 },
  { name: w("Center"), x: 0.5 },
  { name: w("Center right"), x: 0.65 },
  { name: w("Right"), x: 0.75 },
  { name: w("Far right"), x: 0.85 },
];
export const SLOTS = PLACES.map(({ x }) => x);

/** How tall a sprite of scale 1 is against the stage, as the player draws it. */
export const HEIGHT = 0.9;

/** How near a place has to be to hold on to it. */
const REACH = 0.012;

/** A coordinate of the stage, as the script keeps it. */
export const round = (value: number) => Math.round(value * 1000) / 1000;
/** `value`, or the one of `places` that it is near. */
export const hold = (value: number, places: readonly number[]) =>
  places.find((place) => Math.abs(place - value) < REACH) ?? round(value);

export interface Size {
  width: number;
  height: number;
}

/** How the camera shows `stage` in a view of `size`. */
export const lensOf = (stage: StageSnapshot, size: Size): Lens => new Lens(stage, stageRect(size.width, size.height, stage.width / stage.height), size);

/** The place of the stage that is seen at a point of a view of `size`. */
export const placeAt = (stage: StageSnapshot, size: Size, point: Point): Point => lensOf(stage, size).placeAt(point);
