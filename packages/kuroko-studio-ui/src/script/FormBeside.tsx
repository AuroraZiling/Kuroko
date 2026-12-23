import { cleanup, type JSX, signal, View } from "nsh";
import { Popover as BasePopover } from "nsh/base";

import { settings } from "../settings";
import { POPUP } from "../ui";
import { Details } from "./Details";
import type { Visual } from "./visual";

export interface FormBesideProps {
  visual: Visual;
  /** Where its node starts. */
  at: () => number | null | undefined;
  /** What it says to who cannot see it. */
  label: string;
  selected?: boolean;
  class: string;
  /** Puts the caret where the form is about; without it the node is selected. */
  onPress?: () => void;
  /** It can be dragged by itself. */
  onLift?: (page: { x: number; y: number }) => void;
  children: JSX.Element;
}

/**
 * Something in the script with a form. The form is among the details below the stage; while those are hidden it is
 * here, in a popup.
 */
export function FormBeside(props: FormBesideProps): JSX.Element {
  const { visual } = props;
  const open = signal(false);
  cleanup(visual.form(() => props.at() ?? null, () => open.set(true)));
  const lift = (props.onLift
    ? {
        onMoveShouldSetResponder: (_: unknown, moved: { dx: number; dy: number }) => Math.hypot(moved.dx, moved.dy) > 4,
        onResponderTerminationRequest: () => false,
        onResponderGrant: ({ pageX, pageY }: { pageX: number; pageY: number }) => {
          props.onLift!({ x: pageX, y: pageY });
          return true;
        },
        onResponderMove: ({ pageX, pageY }: { pageX: number; pageY: number }) => visual.carry({ x: pageX, y: pageY }),
        onResponderRelease: () => visual.letGo(),
        onResponderTerminate: () => visual.letGo(),
      }
    : {}) as object;
  return (
    <BasePopover
      open={open()}
      placement="bottom"
      align="start"
      offset={6}
      onOpenChange={({ open: now }) => {
        if (now) {
          if (props.onPress) props.onPress();
          else visual.choose(props.at() ?? null);
          // The details show what the text has at the caret.
          visual.write();
          visual.look();
          if (settings().stage) return;
        }
        open.set(now);
        if (!now) visual.editor.focus();
      }}
      {...POPUP}
      popupClass={`${POPUP.popupClass} p-3`}
      trigger={
        <View role="button" accessibilityLabel={props.label} accessibilityState={{ selected: props.selected ?? false }} class={props.class} {...lift}>
          {props.children}
        </View>
      }
    >
      <If when={open()}>
        <View class="w-92">
          <Details studio={visual.studio} />
        </View>
      </If>
    </BasePopover>
  );
}
