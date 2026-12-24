import { type JSX, untracked } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";

import { type Pane as Name, remember, settings } from "../settings";

/** How big each pane is until the writer changes it, and what it keeps to. The page and the stage share by theirs. */
const SIZES: { [name in Name]: { size: number; min: number; max?: number } } = {
  list: { size: 264, min: 208, max: 420 },
  page: { size: 600, min: 320 },
  stage: { size: 690, min: 360 },
  problems: { size: 240, min: 140, max: 480 },
  motion: { size: 304, min: 200, max: 480 },
};

/** Panes in a row, or one below the other, with a line between them to drag. */
export function Panes(props: { axis?: "horizontal" | "vertical"; label: string; children: JSX.Element }): JSX.Element {
  return (
    <ResizablePanelGroup
      axis={props.axis ?? "horizontal"}
      handleAccessibilityLabel={props.label}
      handleClass="bg-border transition-colors duration-120 group-hover:bg-ring group-active:bg-ring group-focus-visible:bg-ring"
      class="flex-1"
    >
      {props.children}
    </ResizablePanelGroup>
  );
}

export interface PaneProps {
  name: Name;
  visible?: boolean;
  /** It keeps its size when the window has more room. */
  fixed?: boolean;
  children: JSX.Element;
}

/** A pane of a size the writer sets, which is kept. */
export function Pane(props: PaneProps): JSX.Element {
  const { size, min, max } = SIZES[props.name];
  // What it was the last time: a drag is the group's own from there on.
  const kept = untracked(() => settings().sizes[props.name]) ?? size;
  return (
    <ResizablePanel
      size={kept}
      minSize={min}
      maxSize={max}
      fixed={props.fixed}
      visible={props.visible ?? true}
      onResize={({ size }) => remember({ sizes: { ...settings().sizes, [props.name]: Math.round(size) } })}
    >
      {props.children}
    </ResizablePanel>
  );
}
