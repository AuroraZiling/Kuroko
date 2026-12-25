import { type JSX, signal, Text, View } from "nsh";
import { Accordion, AccordionHeader, AccordionItem, AccordionPanel, AccordionTrigger } from "nsh/base";

import { Icon, type IconName } from "./Icon";
import { RING } from "./surface";

export interface FoldProps {
  title: string;
  /** What is inside in a few words, at the end of its header. */
  says?: string | null;
  icon?: IconName;
  /** `lg`: a part of a pane. `sm`: more of a form. */
  size?: "sm" | "lg";
  open: boolean;
  onChange: (open: boolean) => void;
  children: JSX.Element;
}

/** How long it takes to open. */
const REVEAL_MS = 400;

/** What is not always needed, under its name. It moves when it is pressed, and not as something else is looked at. */
export function Fold(props: FoldProps): JSX.Element {
  const pressed = signal(false);
  const large = () => props.size === "lg";
  return (
    <Accordion
      value={props.open ? ["it"] : []}
      onChange={({ value }) => {
        pressed.set(true);
        props.onChange(value.length > 0);
        setTimeout(() => pressed.set(false), REVEAL_MS);
      }}
    >
      <AccordionItem value="it">
        <AccordionHeader>
          <AccordionTrigger
            accessibilityLabel={[props.title, props.says].filter(Boolean).join(": ")}
            class={`-mx-2 h-8 flex-row items-center gap-2 rounded-(--radius-control) px-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
          >
            <If when={props.icon}>{(icon) => <Icon name={icon()} size="sm" class="tint-muted-foreground" />}</If>
            <Text class={`shrink-0 ${large() ? "text-body font-semibold text-foreground" : "text-note font-medium text-muted-foreground"}`}>{props.title}</Text>
            <Text class="min-w-0 flex-1 truncate text-right text-note text-faint">{props.says ?? ""}</Text>
            <Icon
              name="chevronDown"
              size="sm"
              class={`tint-faint transition-transform duration-120 ease-out motion-reduce:duration-0 ${props.open ? "" : "-rotate-90"}`}
            />
          </AccordionTrigger>
        </AccordionHeader>
        {/* It cuts off what is past its edges: the rings of the controls have room inside. */}
        <AccordionPanel reveal={pressed()} accessibilityLabel={props.title} class="-mx-1">
          <View class="gap-3 px-1 pt-2 pb-1">{props.children}</View>
        </AccordionPanel>
      </AccordionItem>
    </Accordion>
  );
}
