// A picture that can be gone up to: all of it, its own pixels, or anything between, moved about under the pointer.

import { Image, type JSX, pixelRatio, resource, Shader, shadersAvailable, signal, Text, token, untracked, View, type WheelEvent } from "nsh";
import { type Layer, layerKey, Layers, sizeOf } from "kuroko-player-ui";

import { Button, IconButton } from "../ui";
import { t } from "../words";
import type { Point } from "./hand";
import { lifted } from "./Lift";

interface Size {
  width: number;
  height: number;
}

/** How near it goes at most, in points for each of its pixels, and how far away against the whole of it. */
const [NEAREST, FARTHEST] = [8, 0.5];
/** What a notch of the wheel, and a point of a touchpad, changes. */
const [NOTCH, POINT] = [0.16, 0.0025];
/** Free room around the whole picture, in points. */
const AROUND = 16;

/** Squares behind what can be seen through. */
const CHECKS = `
struct Uniforms { one: vec4f, other: vec4f }
fn shade(uv: vec2f) -> vec4f {
  let cell = floor(uv * nsh.size / 10.0);
  return select(uniforms.one, uniforms.other, (cell.x + cell.y) % 2.0 == 0.0);
}`;

export interface ZoomedProps {
  layers: readonly Layer[];
  /** Where there is nothing of it squares are seen. */
  clear?: boolean;
  /** The shape of the stage: what of the picture it leaves out is darker. */
  crop?: Size | null;
  /** What it is, for who does not see it. */
  label: string;
  /** What else stands beside the buttons. */
  children?: JSX.Element;
  onFailed: (message: string) => void;
}

/** What a stage of this shape shows of a picture that fills it, in pixels of the picture. */
export function cropOf(size: Size, stage: Size): { left: number; top: number; width: number; height: number } {
  const scale = Math.max(stage.width / size.width, stage.height / size.height);
  const [width, height] = [stage.width / scale, stage.height / scale];
  return { left: (size.width - width) / 2, top: (size.height - height) / 2, width, height };
}

export function Zoomed(props: ZoomedProps): JSX.Element {
  const box = signal<Size>({ width: 0, height: 0 });
  /** Points for each pixel; `null` shows all of it. */
  const near = signal<number | null>(null);
  const shift = signal<Point>({ x: 0, y: 0 });
  const lowest = () => props.layers[0]?.url ?? "";
  const size = () => sizeOf(lowest());
  // A file that is no picture, or is gone, says so here, before a view of it stays empty.
  resource(
    () => props.layers.map(({ url }) => url).join("\n"),
    async (urls) => {
      try {
        await Promise.all(urls.split("\n").map((url) => Image.getSize(url)));
      } catch (error) {
        props.onFailed(error instanceof Error ? error.message : String(error));
      }
    },
  );
  const fit = () => {
    const [now, room] = [size(), box()];
    if (now === null || room.width === 0) return 1;
    // A small picture is not made larger than it is.
    return Math.min((room.width - AROUND * 2) / now.width, (room.height - AROUND * 2) / now.height, 1);
  };
  const scale = () => near() ?? fit();
  const rect = () => {
    const now = size();
    if (now === null) return null;
    const [width, height] = [now.width * scale(), now.height * scale()];
    return { left: (box().width - width) / 2 + shift().x, top: (box().height - height) / 2 + shift().y, width, height };
  };
  /** It never goes out of sight. */
  const held = ({ x, y }: Point, at: number): Point => {
    const now = untracked(size);
    if (now === null) return { x: 0, y: 0 };
    const [wide, high] = [Math.max(0, (now.width * at + box().width) / 2 - 80), Math.max(0, (now.height * at + box().height) / 2 - 80)];
    return { x: Math.min(wide, Math.max(-wide, x)), y: Math.min(high, Math.max(-high, y)) };
  };
  const goTo = (to: number, about: Point = { x: box().width / 2, y: box().height / 2 }) => {
    const next = Math.min(NEAREST, Math.max(fit() * FARTHEST, to));
    const by = next / scale();
    const from = { x: about.x - box().width / 2, y: about.y - box().height / 2 };
    const now = shift();
    near.set(next);
    shift.set(held({ x: from.x - (from.x - now.x) * by, y: from.y - (from.y - now.y) * by }, next));
  };
  const wheel = ({ delta, deltaMode, position }: WheelEvent) => {
    if (size() !== null) goTo(scale() * Math.exp(-delta.y * (deltaMode === "lines" ? NOTCH : POINT)), position);
  };
  let from: { page: Point; shift: Point } | null = null;
  const pan = lifted({
    onLift: (page) => {
      from = { page, shift: shift() };
    },
    onCarry: (page) => {
      if (from === null) return;
      if (near() === null) near.set(fit());
      shift.set(held({ x: from.shift.x + page.x - from.page.x, y: from.shift.y + page.y - from.page.y }, scale()));
    },
    onLetGo: () => {
      from = null;
    },
  });
  const whole = () => {
    near.set(null);
    shift.set({ x: 0, y: 0 });
  };
  const own = () => 1 / pixelRatio();
  const crop = () => {
    const [now, stage] = [size(), props.crop];
    if (now === null || !stage) return null;
    return cropOf(now, stage);
  };
  const veils = () => {
    const [cut, now, at] = [crop(), size(), scale()];
    if (cut === null || now === null) return [];
    const [left, top] = [cut.left * at, cut.top * at];
    return [
      { id: "top", left: 0, top: 0, width: now.width * at, height: top },
      { id: "bottom", left: 0, top: now.height * at - top, width: now.width * at, height: top },
      { id: "left", left: 0, top, width: left, height: now.height * at - top * 2 },
      { id: "right", left: now.width * at - left, top, width: left, height: now.height * at - top * 2 },
    ].filter(({ width, height }) => width > 0.5 && height > 0.5);
  };
  return (
    <View class="flex-1">
      <View
        role="image"
        accessibilityLabel={props.label}
        class={`flex-1 overflow-hidden bg-track ${near() === null ? "cursor-zoom-in" : "cursor-grab"}`}
        onLayout={({ bounds }) => box.set({ width: bounds.size.width, height: bounds.size.height })}
        onWheel={wheel}
        onPress={({ clickCount, position }) => {
          if (clickCount === 2) near() === null ? goTo(own(), position) : whole();
        }}
        {...pan}
      >
        <View class="absolute" testID="pictured" style={rect() ?? { left: 0, top: 0, width: 1, height: 1, opacity: 0 }}>
          <If when={props.clear && shadersAvailable()}>
            <Shader class="absolute inset-0" source={CHECKS} uniforms={{ one: token("card"), other: token("muted") }} />
          </If>
          <Each of={[props.layers.map(layerKey).join("\n")]} key={(key) => key}>{() => <Layers layers={props.layers} />}</Each>
          <Each of={veils()} key={({ id }) => id}>
            {(veil) => <View class="absolute bg-veil" testID="cut-off" style={{ left: veil().left, top: veil().top, width: veil().width, height: veil().height }} />}
          </Each>
        </View>
        <If when={size() === null}>
          <View class="absolute inset-0 items-center justify-center">
            <Text class="text-note text-faint">{t("Loading…")}</Text>
          </View>
        </If>
      </View>
      <View class="h-12 flex-row items-center gap-1 border-t border-border px-3">
        <IconButton size="sm" icon="minus" label={t("Farther away")} placement="top" onPress={() => goTo(scale() / 1.25)} />
        <Text testID="nearness" class="w-12 text-center text-note text-muted-foreground tabular-nums">{Math.round(scale() * pixelRatio() * 100)}%</Text>
        <IconButton size="sm" icon="plus" label={t("Nearer")} placement="top" onPress={() => goTo(scale() * 1.25)} />
        <Button size="sm" variant="ghost" onPress={whole}>{t("All of it")}</Button>
        <Button size="sm" variant="ghost" onPress={() => goTo(own())}>100%</Button>
        {props.children}
      </View>
    </View>
  );
}
