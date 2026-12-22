import { createMotion, type JSX, type MotionName, type MotionSpec, reduceMotion, signal, untracked, View } from "nsh";

import { follow } from "../follow";
import { motion } from "../theme";

export interface PresenceProps {
  when: boolean;
  /** `rise`: up 12 points and in. `settle`: in from 0.985, a page. `fade`: in place. */
  motion?: "rise" | "settle" | "fade";
  duration?: number;
  /** Presses beside its controls go to what is under it. */
  open?: boolean;
  class?: string;
  children: JSX.Element;
}

type Moves = Record<NonNullable<PresenceProps["motion"]>, MotionSpec | MotionName>;

const ENTER: Moves = {
  rise: { keyframes: { opacity: [0, 1], translateY: [12, 0] }, easing: "easeOut" },
  settle: { keyframes: { opacity: [0, 1], scale: [0.985, 1] }, easing: "easeOut" },
  fade: "fadeIn",
};
const EXIT: Moves = {
  rise: { keyframes: { opacity: [1, 0], translateY: [0, 12] }, easing: "easeIn" },
  settle: { keyframes: { opacity: [1, 0], scale: [1, 0.985] }, easing: "easeIn" },
  fade: "fadeOut",
};

/** Brings its children in and out, and keeps them until they are out. */
export function Presence(props: PresenceProps) {
  // Who asked for less motion sees a fade in its place.
  const kind = () => (reduceMotion() ? "fade" : (props.motion ?? "fade"));
  const ignoreReduceMotion = true;
  const mounted = signal(untracked(() => props.when));
  const moves = createMotion(
    mounted()
      ? { enter: ENTER[untracked(kind)], duration: props.duration ?? motion.base, ignoreReduceMotion }
      : { initial: { opacity: 0 } },
  );
  follow(
    () => props.when,
    (when) => {
      const duration = props.duration ?? motion.base;
      if (when) {
        mounted.set(true);
        void moves.play(ENTER[kind()], { duration, ignoreReduceMotion });
      } else {
        void moves.play(EXIT[kind()], { duration, ignoreReduceMotion }).then(() => {
          if (!props.when) mounted.set(false);
        });
      }
    },
  );
  return (
    <If when={mounted()}>
      <View class={props.class} style={[moves.style, { pointerEvents: !props.when ? "none" : props.open ? "box-none" : "auto" }]}>
        {props.children}
      </View>
    </If>
  );
}
