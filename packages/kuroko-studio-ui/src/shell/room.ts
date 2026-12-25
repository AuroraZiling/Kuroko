// What the window has room for. It never changes what the writer chose: with more room, everything is where it was.

import { windowSize } from "nsh";

/** What the page of a character needs for the portrait and two fields beside each other. */
export const CAST_MIN = 640;
/** The stage beside a list something is dragged out of: it is only there to be dropped on. */
export const DROP_MIN = 320;

/** Whether the stage and a form of some length have room above each other. Where they have not, the form comes first. */
export const tall = (): boolean => windowSize().height >= 760;
