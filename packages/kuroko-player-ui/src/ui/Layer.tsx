import type { JSX } from "nsh";

import { LayerContext, type LayerOptions, ReachContext } from "./reach";

/** What lies over the rest, as a controller sees it: only what is in here is within its reach while it is open. */
export function Layer(props: LayerOptions & { children: JSX.Element }) {
  const reach = ReachContext();
  if (reach === null) return <>{props.children}</>;
  const { open, close, turn, scroll } = props;
  const layer = reach.over({ open, close, turn, scroll });
  return <LayerContext.Provider value={layer}>{props.children}</LayerContext.Provider>;
}
