import { cleanup, type JSX, Scroll, signal, View, type ViewRef, windowSize } from "nsh";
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
  /** Where the form has the most room, and how high it can be there. */
  const room = signal<{ side: "top" | "bottom"; height: number }>({ side: "bottom", height: LEAST });
  let trigger: ViewRef | undefined;
  const measure = async () => {
    const rect = await trigger?.measure().catch(() => null);
    if (!rect) return;
    const above = rect.pagePosition.y;
    const below = windowSize().height - above - rect.bounds.size.height;
    room.set({ side: below >= Math.min(above, ENOUGH) ? "bottom" : "top", height: Math.max(LEAST, Math.floor(below >= Math.min(above, ENOUGH) ? below : above) - AROUND) });
  };
  // It comes where it stays.
  const show = () => void measure().then(() => open.set(true));
  follow(() => (open() ? windowSize().height : null), (height) => height !== null && void measure());
  cleanup(visual.form(() => props.at() ?? null, show));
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
      placement={room().side}
      align="start"
      offset={OFFSET}
      onOpenChange={({ open: now }) => {
        if (now) {
          if (props.onPress) props.onPress();
          else visual.choose(props.at() ?? null);
          // The details show what the text has at the caret.
          visual.write();
          visual.look();
          if (!visual.studio.staged()) show();
          return;
        }
        open.set(false);
        visual.editor.focus();
      }}
      {...POPUP}
      popupClass={`${POPUP.popupClass} p-3`}
      trigger={
        <View
          ref={(view) => {
            trigger = view;
          }}
          role="button"
          accessibilityLabel={props.label}
          accessibilityState={{ selected: props.selected ?? false }}
          class={props.class}
          {...lift}
        >
          {props.children}
        </View>
      }
    >
      <If when={open()}>
        <View testID="form-beside">
          <Beside studio={visual.studio} room={room().height} onDone={() => open.set(false)} />
        </View>
      </If>
    </BasePopover>
  );
}

/** How far the popup is from what it is about. */
const OFFSET = 6;
/** What of the room above or below is not the form's: the distance, the edges of the popup, and a little of the window. */
const AROUND = OFFSET + 2 * 13 + 10;
/** How high it is in any window. */
const LEAST = 160;
/** As much room below is enough for it to be there. */
const ENOUGH = 460;

/** The form in the popup. It goes as the stage comes back, which has it as well. */
function Beside(props: { studio: Studio; room: number; onDone: () => void }): JSX.Element {
  const { studio } = props;
  follow(() => studio.staged(), (staged) => staged && props.onDone());
  return (
    <Scroll class="-mx-1 w-94" style={{ maxHeight: props.room }}>
      <View class="px-1 py-0.5">
        <Details studio={studio} />
      </View>
    </Scroll>
  );
}
