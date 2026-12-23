import { type JSX, Text, View } from "nsh";

/** How wide the edge is. */
export const EDGE = 2;

/** What can be pressed on the stage: its edge shows under the pointer, and stays while it is being changed. */
export const edge = (held: boolean) =>
  `border-2 border-dashed transition-colors duration-120 ${held ? "border-accent" : "border-transparent hover:border-accent"}`;

/** What it is called, while the pointer or the keyboard is on it. It goes into a `group`. */
export function Tag(props: { label: string; held?: boolean; wrong?: boolean }): JSX.Element {
  return (
    <View
      class={`pointer-events-none max-w-full rounded-(--radius-control) px-1.5 py-0.5 ${props.wrong ? "bg-destructive" : "bg-tip"} ${
        props.held ? "" : "opacity-0 transition-opacity duration-120 group-hover:opacity-100 group-focus-visible:opacity-100"
      }`}
    >
      <Text class={`truncate text-note tabular-nums ${props.wrong ? "text-accent-foreground" : "text-tip-foreground"}`}>
        {props.label}
      </Text>
    </View>
  );
}
