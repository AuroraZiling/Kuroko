import { type InputRef, type Signal, signal } from "nsh";

export interface Search {
  /** What the list is looked through for. */
  query: Signal<string>;
  /** For the field that it is typed in. */
  ref: (field: InputRef) => void;
  /** Shows the whole list again. The keyboard goes back into the field. */
  clear: () => void;
}

/** A list that is looked through by words. `query` is where they are kept, for one that is as it was when it opens again. */
export function searching(query: Signal<string> = signal("")): Search {
  let field: InputRef | undefined;
  return {
    query,
    ref: (input) => {
      field = input;
    },
    clear: () => {
      query.set("");
      field?.focus();
    },
  };
}
