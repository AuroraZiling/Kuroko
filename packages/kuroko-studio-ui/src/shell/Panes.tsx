import { computed, type JSX, untracked } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";

import { type Pane as Name, remember, settings } from "../settings";

/** How big each pane is until the writer changes it, and what it keeps to. The page and the stage share by theirs. */
const SIZES: { [name in Name]: { size: number; min: number; max?: number } } = {
  drawer: { size: 232, min: 200, max: 420 },
  parts: { size: 188, min: 160, max: 280 },
  list: { size: 264, min: 208, max: 420 },
  page: { size: 600, min: 320 },
  controls: { size: 520, min: 400, max: 760 },
  stage: { size: 660, min: 360 },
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
  /** What its size is kept as. Another workspace can have another size for it. */
  name: Name;
  visible?: boolean;
  /** It keeps its size when the window has more room. */
  fixed?: boolean;
  children: JSX.Element;
}

/** A pane of a size the writer sets, which is kept. */
export function Pane(props: PaneProps): JSX.Element {
  const usual = () => SIZES[props.name];
  // Read when the pane begins to be this one: while it is dragged the panel knows better.
  const size = computed(() => {
    const { name } = props;
    return untracked(settings).sizes[name] ?? SIZES[name].size;
  });
  return (
    <ResizablePanel
      size={size()}
      minSize={usual().min}
      maxSize={usual().max}
      fixed={props.fixed}
      visible={props.visible ?? true}
      onResize={({ size }) => remember({ sizes: { ...settings().sizes, [props.name]: Math.round(size) } })}
    >
      {props.children}
    </ResizablePanel>
  );
}
