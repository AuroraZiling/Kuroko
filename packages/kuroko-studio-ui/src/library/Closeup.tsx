import { type JSX, signal, View } from "nsh";
import { FacePicture, type Layer, sizeOf } from "kuroko-player-ui";

import type { CharacterCard, FaceCut } from "../native/types";

/** Where the head of somebody who stands usually is, with what tells their faces apart around it. */
const HEAD: FaceCut = { x: 0.5, y: 0.27, size: 0.42 };
/** The middle of a picture that is wider than high: somebody in a place. */
const MIDDLE: FaceCut = { x: 0.5, y: 0.5, size: 0.96 };
/** How much there is around a face that the card cuts out. */
const AROUND = 1.35;

/** Somebody's face from near by, in the middle of the view around it: their expressions are told apart by it. */
export function Closeup(props: { character?: CharacterCard; layers: readonly Layer[] }): JSX.Element {
  const box = signal({ width: 0, height: 0 });
  const size = () => Math.max(box().width, box().height);
  const cut = (): FaceCut => {
    const face = props.character?.face;
    if (typeof face === "object" && face !== null) return { ...face, size: Math.min(1, face.size * AROUND) };
    const whole = sizeOf(props.layers[0]?.url ?? "");
    return whole !== null && whole.width > whole.height ? MIDDLE : HEAD;
  };
  return (
    <View class="absolute inset-0 overflow-hidden" onLayout={({ bounds }) => box.set({ width: bounds.size.width, height: bounds.size.height })}>
      <View
        class="absolute"
        style={{ left: (box().width - size()) / 2, top: (box().height - size()) / 2, width: size(), height: size() }}
      >
        <FacePicture layers={props.layers} cut={cut()} size={size()} />
      </View>
    </View>
  );
}
