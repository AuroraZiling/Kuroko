// What a game's own TSX works with: the module `kuroko/ui`. The kuroko
// command gives games these declarations, so this file imports only `nsh`.

import type { JSX } from "nsh";

/** A value of a script variable, or what crosses `@call`. */
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };

/** What a screen called with `@call ui:Name(...)` gets. */
export interface CallProps {
  /** The arguments, checked against `args_schema`. */
  args: { [name: string]: Json };
  /** The story's variables when it was called, by name. Changing them changes nothing. */
  variables: { [name: string]: Json };
  /** The language the story is told in, such as `ja`. */
  language: string;
  /** Ends the call with a JSON value. The story goes on when it fits `returns_schema`. */
  complete: (value?: Json) => void;
}

/** What `ui/HudOverlay.tsx` gets. */
export interface HudProps {
  /** The story's variables, `persistent.` ones included; follows the story. */
  variables: () => { [name: string]: Json };
  /** The language the story is told in, such as `ja`; follows the player's choice. */
  language: () => string;
}

/** The default export of the module of a `ui:` call. */
export type CallScreen = (props: CallProps) => JSX.Element;
/** What a `logic:name` call runs: the export `name` of its module. */
export type CallFunction = (args: { [name: string]: Json }) => Json | undefined | Promise<Json | undefined>;
/** The default export of `ui/HudOverlay.tsx`. */
export type HudOverlay = (props: HudProps) => JSX.Element;

/** What a game's compiled UI calls when it is loaded. The kuroko command writes the module that does. */
export interface CustomUiApi {
  screen(target: string, component: CallScreen): void;
  function(target: string, run: CallFunction): void;
  hud(component: HudOverlay): void;
}
