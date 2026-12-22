import type { JSX } from "nsh";
import { Popover as Base } from "nsh/base";

import { POPUP } from "./surface";

export interface PopoverProps {
  label: string;
  open?: boolean;
  placement?: "top" | "bottom" | "left" | "right";
  align?: "start" | "center" | "end";
  trigger: JSX.Element;
  onOpenChange?: (open: boolean) => void;
  children: JSX.Element;
}

/** Controls beside what they change. */
export function Popover(props: PopoverProps) {
  return (
    <Base
      accessibilityLabel={props.label}
      open={props.open}
      placement={props.placement ?? "bottom"}
      align={props.align ?? "start"}
      offset={6}
      onOpenChange={({ open }) => props.onOpenChange?.(open)}
      {...POPUP}
      popupClass={`${POPUP.popupClass} p-3`}
      trigger={props.trigger}
    >
      {props.children}
    </Base>
  );
}
