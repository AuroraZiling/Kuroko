// The interface's own measure: it is laid out for 1280 × 720 points and drawn
// at the size of the window.

import { context, type JSX, safeArea, View } from "nsh";

import type { Rect } from "../stage/StageRenderer";

export interface Frame {
  /** The room there is, in interface points. */
  width: number;
  height: number;
  /** Window points per interface point. */
  scale: number;
  /** Too narrow for two columns, as on an upright phone. */
  compact: boolean;
  /** Only a picture of the interface: nothing in it is a stop of the keyboard. */
  picture: boolean;
}

/** The frame around a component. */
export const FrameContext = context<() => Frame>(() => ({ width: 1280, height: 720, scale: 1, compact: false, picture: false }));

const SMALLEST = 0.62;

/** The scale of an interface that fills `width` × `height` window points. */
export function interfaceScale(width: number, height: number): number {
  const fits = height > width ? width / 640 : Math.min(width / 1280, height / 720);
  return Math.max(SMALLEST, fits);
}

export interface FrameProps {
  /** Where it lies in the window. */
  rect: Rect;
  /** Presses beside its controls go to what is under it. */
  open?: boolean;
  /** A picture of the interface: however small, it is laid out as in a window of its own. */
  picture?: boolean;
  children: JSX.Element;
}

/** Lays its children out in interface points and draws them scaled into `rect`. */
export function InterfaceFrame(props: FrameProps) {
  const frame = (): Frame => {
    const { width, height } = props.rect;
    const scale = props.picture ? Math.min(width / 1280, height / 720) : interfaceScale(width, height);
    return { width: width / scale, height: height / scale, scale, compact: width / scale < 900, picture: props.picture === true };
  };
  return (
    <FrameContext.Provider value={frame}>
      <View
        class="absolute left-0 top-0"
        style={{
          pointerEvents: props.open ? "box-none" : "auto",
          width: frame().width,
          height: frame().height,
          transformOrigin: "top left",
          transform: [{ translateX: props.rect.x }, { translateY: props.rect.y }, { scale: frame().scale }],
        }}
      >
        {props.children}
      </View>
    </FrameContext.Provider>
  );
}

/** The system's own parts of the screen, in interface points; for a frame that reaches the window's edges. */
export function useInsets(): () => { top: number; right: number; bottom: number; left: number } {
  const frame = FrameContext();
  return () => {
    const { scale } = frame();
    const { top, right, bottom, left } = safeArea();
    return { top: top / scale, right: right / scale, bottom: bottom / scale, left: left / scale };
  };
}
