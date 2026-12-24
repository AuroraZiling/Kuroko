// What the camera makes of the stage. `Lens` in `crates/kuroko-stage-gpu/src/painter.rs` is the same for the graphics
// card: what changes here changes there.

import type { StageSnapshot } from "../runtime/protocol";

export interface Size {
  width: number;
  height: number;
}

export interface CameraPlace {
  zoom: number;
  x: number;
  y: number;
  /** How far it leans to the right, in degrees: what it sees leans to the left. */
  roll: number;
}

export const cameraOf = ({ zoom, x, y, roll = 0 }: StageSnapshot["camera"]): CameraPlace => ({ zoom, x, y, roll });

const radians = (degrees: number) => (degrees * Math.PI) / 180;

/**
 * How near a camera goes: as its `zoom` says, or as near as it takes for the backdrop to fill the corners of a picture
 * that is turned. `view` is what the backdrop fills, and `stage` how large the stage in it is.
 */
export function nearEnough({ zoom, x, y, roll }: CameraPlace, view: Size, stage: Size): number {
  if (roll === 0) return zoom;
  const [s, c] = [Math.abs(Math.sin(radians(roll))), Math.abs(Math.cos(radians(roll)))];
  // How much wider and higher than the view a box is that holds it turned.
  const wide = c + (s * view.height) / view.width;
  const high = c + (s * view.width) / view.height;
  // How much of the backdrop is left around the place the camera looks at.
  const left = (pan: number, stage: number, view: number) => Math.max(1e-3, 1 - (2 * Math.abs(pan) * stage) / view);
  const filled = Math.max(wide / left(x, stage.width, view.width), high / left(y, stage.height, view.height));
  return Math.max(zoom, Math.min(filled, zoom * Math.max(wide, high)));
}

export interface Place {
  x: number;
  y: number;
}

/** `away` turned about its beginning by `degrees`, clockwise. */
export function turned({ x, y }: Place, degrees: number): Place {
  const [s, c] = [Math.sin(radians(degrees)), Math.cos(radians(degrees))];
  return { x: x * c - y * s, y: x * s + y * c };
}

/** How the camera of `snapshot` shows a stage of that size in the middle of `view`, once everything is in its place. */
export class Lens {
  readonly #camera: CameraPlace;
  readonly zoom: number;

  constructor(
    snapshot: StageSnapshot,
    private stage: Size,
    private view: Size,
  ) {
    this.#camera = cameraOf(snapshot.camera);
    this.zoom = nearEnough(this.#camera, view, stage);
  }

  /** How far what stands upright leans, in degrees, clockwise. */
  get turn(): number {
    return -this.#camera.roll;
  }

  /** Where a place of the stage, from 0 to 1, is in the view. */
  seen({ x, y }: Place): Place {
    const { width, height } = this.stage;
    const away = { x: (x - 0.5 - this.#camera.x) * this.zoom * width, y: (y - 0.5 - this.#camera.y) * this.zoom * height };
    const at = turned(away, this.turn);
    return { x: this.view.width / 2 + at.x, y: this.view.height / 2 + at.y };
  }

  /** The place of the stage that is seen there. */
  placeAt({ x, y }: Place): Place {
    const { x: across, y: down } = this.across({ x: x - this.view.width / 2, y: y - this.view.height / 2 });
    return { x: across + 0.5 + this.#camera.x, y: down + 0.5 + this.#camera.y };
  }

  /** How far something is moved on the stage that is moved by `way` in the view. */
  across(way: Place): Place {
    const { x, y } = turned(way, -this.turn);
    return { x: x / this.zoom / this.stage.width, y: y / this.zoom / this.stage.height };
  }
}
