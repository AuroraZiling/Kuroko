import type { JSX } from "nsh";

import { remember, settings } from "../settings";
import { Fold, type FoldProps } from "../ui";

export interface FoldedProps extends Omit<FoldProps, "open" | "onChange" | "says"> {
  /** What Studio remembers it by. */
  id: string;
  /** Whether it is open until the writer says otherwise. */
  usual?: boolean;
  /** What is inside in a few words, while that is not seen. */
  says?: string | null;
  /** What holds for all of it, while it is. */
  about?: string;
}

/** A part of a form that stays open or closed as the writer had it last. */
export function Folded(props: FoldedProps): JSX.Element {
  const open = () => settings().folds[props.id] ?? props.usual ?? false;
  return (
    <Fold
      title={props.title}
      icon={props.icon}
      size={props.size}
      says={open() ? props.about : props.says}
      open={open()}
      onChange={(now) => remember({ folds: { ...settings().folds, [props.id]: now } })}
    >
      {props.children}
    </Fold>
  );
}
