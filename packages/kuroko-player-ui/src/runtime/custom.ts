// A game's own TSX: the screens and functions of `ui/extensions.json`, and
// `ui/HudOverlay.tsx`.

import type { CallFunction, CallScreen, CustomUiApi, HudOverlay } from "./game-ui";

export type { CallFunction, CallProps, CallScreen, CustomUiApi, HudOverlay, HudProps } from "./game-ui";

/** What a game brings: each by its `@call` target. */
export interface CustomUi {
  screens: ReadonlyMap<string, CallScreen>;
  functions: ReadonlyMap<string, CallFunction>;
  hud: HudOverlay | null;
  /** They run somewhere else, not in this host: here the story goes on with their mock values. */
  elsewhere?: boolean;
}

export const NO_CUSTOM_UI: CustomUi = { screens: new Map(), functions: new Map(), hud: null };

/** For a host that does not run what a game brings. */
export const STAND_INS: CustomUi = { ...NO_CUSTOM_UI, elsewhere: true };

/** Collects what a game registers. */
export function collector(): { api: CustomUiApi; ui: CustomUi } {
  const screens = new Map<string, CallScreen>();
  const functions = new Map<string, CallFunction>();
  const ui = { screens, functions, hud: null as HudOverlay | null };
  const api: CustomUiApi = {
    screen: (target, component) => void screens.set(target, component),
    function: (target, run) => void functions.set(target, run),
    hud(component) {
      ui.hud = component;
    },
  };
  return { api, ui };
}
