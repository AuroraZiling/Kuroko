// The classes that more than one control shares.

/** The keyboard's ring. */
export const RING = "focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring";

/** What every pressable shares: its hover, its press and the ring. */
export const PRESSABLE = `transition duration-120 ease-out disabled:opacity-45 ${RING}`;

/** A row of a list that is open: a wash with an edge, which the wash under the pointer has not. */
export const OPEN = "border border-input bg-selected";
/** The other rows: their edge does not show, so that no words move. */
export const SHUT = "border border-transparent hover:bg-hover active:bg-press";

/** Something to type or choose in. */
export const FIELD =
  "rounded-(--radius-control) border border-input bg-field transition-colors duration-120 disabled:opacity-45";

/** A popup and how it comes out of what opened it. */
export const POPUP = {
  popupClass:
    "rounded-(--radius-popup) border border-border bg-popover p-1 shadow-lg transition duration-120 ease-out motion-reduce:duration-0",
  popupStartingClass: "opacity-0 -translate-y-1",
  popupEndingClass: "opacity-0",
} as const;

/** A row of a popup: the pointer and the keyboard move the same highlight. */
export const POPUP_ROW =
  "group h-8 flex-row items-center gap-2 rounded-(--radius-control) px-2 outline-none focus:bg-hover disabled:opacity-45";
