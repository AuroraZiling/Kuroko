import { computed, type JSX, untracked } from "nsh";
import { ResizablePanel, ResizablePanelGroup } from "nsh/base";

import { type Pane as Name, remember, settings } from "../settings";

/** The line between two panes. */
const LINE = 1;

/**
 * How big each pane is until the writer changes it, and what it keeps to. The page and the stage share by theirs: in a
 * window of 1480 points these are what they get, beside the drawer. For the rehearsal they are `script` and `theater`,
 * and where a language is gone through `queue` and `review`.
 */
const SIZES: { [name in Name]: { size: number; min: number; max?: number } } = {
  drawer: { size: 216, min: 200, max: 420 },
  parts: { size: 188, min: 160, max: 280 },
  list: { size: 264, min: 208, max: 420 },
  page: { size: 704, min: 320 },
  controls: { size: 520, min: 400, max: 760 },
  stage: { size: 558, min: 360 },
  script: { size: 440, min: 320 },
  theater: { size: 822, min: 420 },
  queue: { size: 560, min: 340 },
  review: { size: 731, min: 440 },
  problems: { size: 240, min: 140, max: 480 },
  motion: { size: 304, min: 200, max: 480 },
};

/** The least that these panes take beside each other. */
export const least = (names: readonly Name[]) => names.reduce((sum, name) => sum + SIZES[name].min + LINE, -LINE);

/**
 * How big the panes `names`, which keep their size, can be in `room`: as big as the writer has them, and where that is
 * too much the last ones give way first. It is never kept: with more room they are as they were.
 */
export function squeezed(names: readonly Name[], room: number): { readonly [name in Name]?: number } {
  const { sizes } = untracked(settings);
  const fit: { [name in Name]?: number } = Object.fromEntries(names.map((name) => [name, sizes[name] ?? SIZES[name].size]));
  let over = names.reduce((sum, name) => sum + fit[name]! + LINE, 0) - room;
  for (const name of [...names].reverse()) {
    if (over <= 0) break;
    const give = Math.min(over, Math.max(0, fit[name]! - SIZES[name].min));
    fit[name]! -= give;
    over -= give;
  }
  return fit;
}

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
  /** As big as it can be where the window has no room for what the writer chose, from `squeezed`. */
  most?: number;
  /** What it needs at least, where that is not what such a pane usually needs. */
  least?: number;
  children: JSX.Element;
}

/** A pane of a size the writer sets, which is kept. */
export function Pane(props: PaneProps): JSX.Element {
  const usual = () => SIZES[props.name];
  // Read when the pane begins to be this one: while it is dragged the panel knows better.
  const size = computed(() => {
    const { name, most = Infinity } = props;
    return Math.min(untracked(settings).sizes[name] ?? SIZES[name].size, most);
  });
  return (
    <ResizablePanel
      size={size()}
      minSize={props.least ?? usual().min}
      maxSize={usual().max}
      fixed={props.fixed}
      visible={props.visible ?? true}
      onResize={({ size }) => remember({ sizes: { ...settings().sizes, [props.name]: Math.round(size) } })}
    >
      {props.children}
    </ResizablePanel>
  );
}
