import { type AnimatedNode, createMotion, type JSX, View } from "nsh";

import { motion } from "../theme";

export interface SettleProps {
  /** The scale it comes in from. */
  from: number;
  class?: string;
  children: JSX.Element;
}

/** Grows its children into place once, as what holds them fades in. */
export function Settle(props: SettleProps) {
  const moves = createMotion({ enter: { keyframes: { scale: [props.from, 1] }, spring: motion.settle } });
  return (
    <View class={props.class} style={{ opacity: moves.opacity as AnimatedNode, transform: moves.transform }}>
      {props.children}
    </View>
  );
}
