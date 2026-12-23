import { keymap, Text } from "nsh";
import { Tooltip as Base } from "nsh/base";

export interface TooltipProps {
  label: string;
  /** The keys that do the same, as `keymap` writes them. */
  keys?: string;
  placement?: "top" | "bottom" | "left" | "right";
}

/** What a control without words is called. It goes inside the control. */
export function Tooltip(props: TooltipProps) {
  return (
    <Base
      placement={props.placement ?? "bottom"}
      offset={6}
      delay={450}
      class="flex-row items-center gap-2 rounded-(--radius-control) bg-tip px-2 py-1 shadow-md transition-opacity duration-120"
      startingClass="opacity-0"
      endingClass="opacity-0"
    >
      <Text class="text-note text-tip-foreground">{props.label}</Text>
      <If when={props.keys}>
        {(keys) => <Text class="text-note text-tip-foreground/65">{keymap.label(keys())}</Text>}
      </If>
    </Base>
  );
}
