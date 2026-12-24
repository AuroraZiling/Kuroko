import { View } from "nsh";

import type { Player } from "../player";
import type { FaceView } from "../runtime/protocol";
import { type Layer, layered, layerKey, Layers, sizeOf } from "../stage/Layers";
import { FacePlaceholder } from "../stage/Placeholder";

/** The color of a character without a card. */
const NOBODY = "#94a3b8";

export interface FaceProps {
  player: Player;
  face: FaceView;
  /** In interface points. */
  size: number;
}

export interface FacePictureProps {
  /** From the back to the front. */
  layers: readonly Layer[];
  /** The part of them that is the face; all of it without one. */
  cut?: { x: number; y: number; size: number };
  /** In interface points. */
  size: number;
}

/** The pictures of a face in a square of `size`, in a frame that cuts off the rest. */
export function FacePicture(props: FacePictureProps) {
  const shape = () => sizeOf(props.layers[0]?.url ?? "");
  /** Where the whole picture lies, for the part of it to fill the square. */
  const place = () => {
    const { cut, size } = props;
    const { width: wide, height: high } = shape() ?? { width: 1, height: 1 };
    if (cut === undefined) return { left: 0, top: 0, width: size, height: size };
    const height = size / cut.size;
    const width = (height * wide) / high;
    return { left: size / 2 - cut.x * width, top: size / 2 - cut.y * height, width, height };
  };
  return (
    // Before its shape is known nobody can say where the face is.
    <View class="absolute" style={{ ...place(), opacity: props.cut === undefined || shape() !== null ? 1 : 0 }}>
      <Layers layers={props.layers} />
    </View>
  );
}

/** What tells two faces apart: one that stays through several lines is not drawn anew. */
export const faceKey = ({ character, expression, layers, offsets }: FaceView): string =>
  [character, expression, ...layered(layers, offsets, String).map(layerKey)].join("|");

/** The square with the face of who speaks: a picture of its own, or the part of their sprite where it is. */
export function Face(props: FaceProps) {
  const { layers, offsets, cut, character, expression } = props.face;
  const card = () => props.player.game().cast.find(({ id }) => id === character);
  return (
    <View
      accessibilityElementsHidden
      class="overflow-hidden rounded-(--radius)"
      style={{ width: props.size, height: props.size }}
    >
      {layers.length === 0 ? (
        <FacePlaceholder name={card()?.name ?? character} color={card()?.color ?? NOBODY} expression={expression} size={props.size} />
      ) : (
        <FacePicture layers={layered(layers, offsets, (layer) => props.player.url(layer))} cut={cut} size={props.size} />
      )}
    </View>
  );
}
