import { type AnimatedValue, createAnimatedValue, Easing, reduceMotion, type Signal, signal, type WheelEvent } from "nsh";

import type { Box, Point } from "./links";

/** As far as the board zooms. */
const NEAREST = 2;
const FARTHEST = 0.1;
const GLIDE = { duration: 120, easing: Easing.out(Easing.cubic) };
const TRAVEL = { duration: 180, easing: Easing.out(Easing.cubic) };

/** A wheel's line, in points. */
const WHEEL_LINE = 32;

/**
 * Where the board is looked at from. The three values move what is drawn by themselves; what they are heading for is
 * known here.
 */
export class Camera {
  readonly x: AnimatedValue = createAnimatedValue(0);
  readonly y: AnimatedValue = createAnimatedValue(0);
  readonly zoom: AnimatedValue = createAnimatedValue(1);
  /** The zoom it heads for. */
  readonly level: Signal<number> = signal(1);
  #at: Point = { x: 0, y: 0 };
  /** Somebody went somewhere: the board stays there. */
  steered = false;
  /** The size of the window onto the board. */
  view = { width: 0, height: 0 };
  /** How much of its sides something else lies over. */
  covered = { top: 0, right: 0, bottom: 0 };
  /** Called each time it goes somewhere. */
  moved: () => void = () => {};

  /** What nothing lies over. */
  #open(): { width: number; height: number } {
    const { top, right, bottom } = this.covered;
    return { width: this.view.width - right, height: this.view.height - top - bottom };
  }

  /** Where a point of the view is on the board. */
  world({ x, y }: Point): Point {
    const zoom = this.level();
    return { x: (x - this.#at.x) / zoom, y: (y - this.#at.y) / zoom };
  }

  /** Where it looks from, to come back to it. */
  place(): Point & { zoom: number } {
    return { ...this.#at, zoom: this.level() };
  }

  /** Looks from where somebody was before. */
  comeBack({ x, y, zoom }: Point & { zoom: number }): void {
    this.steered = true;
    this.#go({ x, y }, Math.min(NEAREST, Math.max(FARTHEST, zoom)), null);
  }

  /** Whether some of `box` can be seen. */
  sees(box: Box): boolean {
    const [zoom, { x, y }] = [this.level(), this.#at];
    const { width, height } = this.#open();
    const [left, top] = [x + box.x * zoom, y + box.y * zoom - this.covered.top];
    return left < width && top < height && left + box.width * zoom > 0 && top + box.height * zoom > 0;
  }

  #go(at: Point, zoom: number, motion: typeof GLIDE | null): void {
    this.#at = at;
    this.level.set(zoom);
    this.moved();
    const goals = [[this.x, at.x], [this.y, at.y], [this.zoom, zoom]] as const;
    for (const [value, goal] of goals) {
      // All three take the same way, so that the point under the pointer stays there.
      if (motion === null || reduceMotion()) value.set(goal);
      else void value.timing(goal, motion);
    }
  }

  /** The pointer left it here. */
  dropped(at: Partial<Point>): void {
    this.steered = true;
    this.#at = { ...this.#at, ...at };
    // A zoom that still went on ends with it.
    this.#go(this.#at, this.level(), null);
  }

  scroll(dx: number, dy: number, steps: boolean): void {
    this.steered = true;
    this.#go({ x: this.#at.x - dx, y: this.#at.y - dy }, this.level(), steps ? GLIDE : null);
  }

  /** What a wheel, or two fingers on a trackpad, do: they move the board, and with Control they zoom. */
  wheel({ delta, deltaMode, modifiers, position }: WheelEvent): void {
    const steps = deltaMode === "lines";
    const [dx, dy] = steps ? [delta.x * WHEEL_LINE, delta.y * WHEEL_LINE] : [delta.x, delta.y];
    if (modifiers.control || modifiers.platform) this.zoomBy(Math.exp(-dy / (steps ? 480 : 120)), position, steps);
    else if (modifiers.shift && dx === 0) this.scroll(dy, 0, steps);
    else this.scroll(dx, dy, steps);
  }

  /** Zooms around a point of the view, or around its middle. */
  zoomBy(factor: number, around?: Point, steps = true): void {
    const { x, y } = around ?? { x: this.view.width / 2, y: this.view.height / 2 };
    const now = this.level();
    const zoom = Math.min(NEAREST, Math.max(FARTHEST, now * factor));
    if (zoom === now) return;
    this.steered = true;
    const at = { x: x - ((x - this.#at.x) * zoom) / now, y: y - ((y - this.#at.y) * zoom) / now };
    this.#go(at, zoom, steps ? GLIDE : null);
  }

  /** Shows all of `box`, no nearer than it is. `least` is the zoom at which it is still read. */
  show(box: Box, least = FARTHEST, moving = true): void {
    const { width, height } = this.#open();
    const { top } = this.covered;
    const margin = 48;
    const fit = Math.min((width - margin * 2) / box.width, (height - margin * 2) / box.height, 1);
    const zoom = Math.max(fit, least);
    const place = (size: number, start: number, length: number) =>
      // What does not fit is seen from its start.
      length * zoom + margin * 2 > size && fit < zoom ? margin - start * zoom : (size - length * zoom) / 2 - start * zoom;
    this.#go({ x: place(width, box.x, box.width), y: top + place(height, box.y, box.height) }, zoom, moving ? TRAVEL : null);
  }

  /** Moves just as far as it takes to see `box`. */
  reveal(box: Box, moving = true): void {
    const zoom = this.level();
    const margin = 32;
    const { width, height } = this.#open();
    const { top } = this.covered;
    const into = (at: number, start: number, length: number, size: number) => {
      const [from, to] = [at + start * zoom, at + (start + length) * zoom];
      if (from < margin) return at + margin - from;
      return to > size - margin ? at + size - margin - to : at;
    };
    const at = {
      x: into(this.#at.x, box.x, box.width, width),
      y: top + into(this.#at.y - top, box.y, box.height, height),
    };
    if (at.x !== this.#at.x || at.y !== this.#at.y) this.#go(at, zoom, moving ? TRAVEL : null);
  }

  /** Whether all of `box` can be seen at once, as near as it is. */
  holds(box: Box): boolean {
    const [zoom, margin] = [this.level(), 32];
    const { width, height } = this.#open();
    return box.width * zoom + margin * 2 <= width && box.height * zoom + margin * 2 <= height;
  }

  /** Brings the middle of `box` into the middle. */
  center(box: Box): void {
    this.steered = true;
    const zoom = this.level();
    const { width, height } = this.#open();
    const middle = (size: number, start: number, length: number) => size / 2 - (start + length / 2) * zoom;
    this.#go({ x: middle(width, box.x, box.width), y: this.covered.top + middle(height, box.y, box.height) }, zoom, TRAVEL);
  }
}
