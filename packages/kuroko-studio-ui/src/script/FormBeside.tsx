import { cleanup, type JSX, Scroll, signal, View, windowSize } from "nsh";
import { Popover as BasePopover } from "nsh/base";
import { follow } from "kuroko-player-ui";

import type { Studio } from "../studio";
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
          if (visual.studio.staged()) return;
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
        <Beside studio={visual.studio} onDone={() => open.set(false)} />
      </If>
    </BasePopover>
  );
}

/** What of the window's height the popup leaves, and how high it may always be. */
const AROUND = 200;
const LEAST = 280;

/** The form in the popup. It goes as the stage comes back, which has it as well. */
function Beside(props: { studio: Studio; onDone: () => void }): JSX.Element {
  const { studio } = props;
  follow(() => studio.staged(), (staged) => staged && props.onDone());
  return (
    <Scroll class="-mx-1 w-94" style={{ maxHeight: Math.max(LEAST, windowSize().height - AROUND) }}>
      <View class="px-1 py-0.5">
        <Details studio={studio} />
      </View>
    </Scroll>
  );
}
