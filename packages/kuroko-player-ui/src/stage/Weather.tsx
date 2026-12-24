import { Canvas, type CanvasRenderingContext2D, computed, effect, Image, reduceMotion, signal, View } from "nsh";

import type { Particles } from "../runtime/protocol";
import type { Strengths } from "./Effects";
import { type Lens, type Piece, piecesAt } from "./particles";
import { css } from "./play";

export interface WeatherProps {
  effects: Strengths;
  /** What there can be, by name. */
  particles: Readonly<Record<string, Particles>>;
  url: (path: string) => string;
  /** The clock of what moves, in seconds. */
  time: number;
  /** The stage as the camera shows it now. */
  lens: Lens;
  /** The view's size in points, and the stage's height. */
  width: number;
  height: number;
  stage: number;
}

/** Those of `on` that fall and float, and how strong they are. */
export const weatherOf = (on: Readonly<Record<string, number>>, particles: Readonly<Record<string, Particles>>) =>
  Object.entries(on).filter(([name, amount]) => name in particles && amount > 0.004);

/** What falls and floats over the stage, drawn anew for each picture. */
export function Weather(props: WeatherProps) {
  /** The shapes of the pictures that are there: width over height. */
  const shapes = signal<Readonly<Record<string, number>>>({});
  const on = () => weatherOf(props.effects.now(), props.particles);
  const files = computed(() => [...new Set(on().flatMap(([name]) => props.particles[name]!.pictures.slice(0, 3)))].join("\n"));
  effect(() => {
    for (const file of files().split("\n").filter(Boolean)) {
      const shaped = ({ width, height }: { width: number; height: number }) =>
        shapes.update((all) => ({ ...all, [file]: width / Math.max(1, height) }));
      // One that is not there falls nowhere.
      Image.getSize(props.url(file)).then(shaped, () => {});
    }
  });
  const draw = (cx: CanvasRenderingContext2D) => {
    const time = reduceMotion() ? 0 : props.time;
    for (const [name, amount] of on()) {
      const kind = props.particles[name]!;
      const pictures = kind.pictures.slice(0, 3);
      if (pictures.some((file) => shapes()[file] === undefined)) continue;
      const pieces = piecesAt(kind, amount, time, props.lens);
      cx.save();
      if (pictures.length === 0 && kind.shape === "streak") {
        // Wet air is darker.
        cx.globalAlpha = 0.14 * amount;
        cx.fillStyle = "#000000";
        cx.fillRect(0, 0, props.width, props.height);
      }
      cx.translate(props.width / 2, props.height / 2);
      cx.rotate((-props.lens.roll * Math.PI) / 180);
      cx.scale(props.stage, props.stage);
      if (kind.glow) cx.globalCompositeOperation = "lighter";
      if (pictures.length > 0) pasted(cx, pieces, pictures.map((file) => ({ url: props.url(file), shape: shapes()[file]! })));
      else if (kind.shape === "petal") petals(cx, pieces);
      else grouped(cx, pieces, kind.shape);
      cx.restore();
    }
  };
  return (
    <View class="pointer-events-none absolute inset-0">
      <Canvas class="absolute inset-0" draw={draw} />
    </View>
  );
}

function pasted(cx: CanvasRenderingContext2D, pieces: readonly Piece[], pictures: readonly { url: string; shape: number }[]) {
  for (const piece of pieces) {
    const { url, shape } = pictures[piece.picture]!;
    cx.save();
    cx.globalAlpha = piece.alpha;
    cx.translate(piece.x, piece.y);
    cx.rotate(piece.angle);
    cx.drawImage(url, -piece.wide * shape, -piece.high, piece.wide * shape * 2, piece.high * 2);
    cx.restore();
  }
}

/** An egg with its point below and a notch above, from -1 to 1. */
const PETAL: readonly (readonly [x: number, y: number])[] = (() => {
  const side = [-0.94, -0.85, -0.7, -0.5, -0.25, 0, 0.25, 0.5, 0.7, 0.84, 0.91].map((up) => {
    return [(0.66 + 0.2 * up) * Math.sqrt(1 - (up / 0.94) ** 2), -up] as const;
  });
  return [...side, [0, -0.7], ...side.reverse().map(([x, y]) => [-x, y] as const)];
})();

function petals(cx: CanvasRenderingContext2D, pieces: readonly Piece[]) {
  for (const piece of pieces) {
    const [c, s] = [Math.cos(piece.angle), Math.sin(piece.angle)];
    cx.globalAlpha = piece.alpha * (1 - Math.min(piece.far, 1) * 0.25);
    cx.fillStyle = css(piece.color);
    cx.beginPath();
    PETAL.forEach(([x, y], i) => {
      const [across, along] = [x * piece.wide, y * piece.high];
      const [px, py] = [piece.x + across * c - along * s, piece.y + across * s + along * c];
      if (i === 0) cx.moveTo(px, py);
      else cx.lineTo(px, py);
    });
    cx.closePath();
    cx.fill();
  }
}

/** How many strengths are told apart: pieces of one strength are drawn together. */
const STRENGTHS = 8;

/** Rings that together are as soft as one piece: how large each is, and how opaque. */
const SOFT = {
  mote: [
    [0.85, 0.1],
    [0.6, 0.18],
    [0.38, 0.28],
    [0.18, 0.45],
  ],
  flake: [
    [0.95, 0.25],
    [0.78, 0.45],
    [0.6, 0.65],
  ],
  streak: [[1, 0.8]],
} as const;

function grouped(cx: CanvasRenderingContext2D, pieces: readonly Piece[], shape: "streak" | "flake" | "mote") {
  const groups: Piece[][] = Array.from({ length: STRENGTHS }, () => []);
  for (const piece of pieces) if (piece.alpha > 0.01) groups[Math.min(STRENGTHS - 1, Math.floor(piece.alpha * STRENGTHS))]!.push(piece);
  groups.forEach((group, strength) => {
    if (group.length === 0) return;
    // They differ in color less than an eye sees at this size.
    cx.fillStyle = css(group[0]!.color);
    for (const [size, share] of SOFT[shape]) {
      cx.globalAlpha = ((strength + 0.5) / STRENGTHS) * share;
      cx.beginPath();
      for (const { x, y, wide, high, angle } of group) {
        if (shape === "streak") {
          // Thin where it was, wide where it is.
          const [c, s] = [Math.cos(angle), Math.sin(angle)];
          const [endX, endY] = [x - high * s, y + high * c];
          cx.moveTo(x + high * s, y - high * c);
          cx.lineTo(endX - wide * 1.4 * c, endY - wide * 1.4 * s);
          cx.lineTo(endX + wide * 1.4 * c, endY + wide * 1.4 * s);
        } else {
          cx.moveTo(x + high * size, y);
          cx.arc(x, y, high * size, 0, Math.PI * 2);
        }
      }
      cx.fill();
    }
  });
}
