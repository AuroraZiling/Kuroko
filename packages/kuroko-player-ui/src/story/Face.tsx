import { Image, signal, untracked, View } from "nsh";

import type { Player } from "../player";
import type { FaceView } from "../runtime/protocol";
import { FacePlaceholder } from "../stage/Placeholder";

/** Width over height of the pictures that were shown: one that comes back is in its place at once. */
const shapes = new Map<string, number>();

/** The color of a character without a card. */
const NOBODY = "#94a3b8";

export interface FaceProps {
  player: Player;
  face: FaceView;
  /** In interface points. */
  size: number;
}

export interface FacePictureProps {
  /** Where the pictures are loaded from, from the back to the front. */
  layers: readonly string[];
  /** The part of them that is the face; all of it without one. */
  cut?: { x: number; y: number; size: number };
  /** In interface points. */
  size: number;
}

/** The pictures of a face in a square of `size`, in a frame that cuts off the rest. */
export function FacePicture(props: FacePictureProps) {
  const first = () => props.layers[0] ?? "";
  const aspect = signal(shapes.get(untracked(first)) ?? null);
  /** Where the whole picture lies, for the part of it to fill the square. */
  const place = () => {
    const { cut, size } = props;
    if (cut === undefined) return { left: 0, top: 0, width: size, height: size };
    const height = size / cut.size;
    const width = height * (aspect() ?? 1);
    return { left: size / 2 - cut.x * width, top: size / 2 - cut.y * height, width, height };
  };
  return (
    <Each of={props.layers as string[]} key={(layer) => layer}>
      {(layer) => (
        <Image
          src={layer()}
          fadeDuration={0}
          class="absolute object-contain"
          // Before its shape is known nobody can say where the face is.
          style={{ ...place(), opacity: props.cut === undefined || aspect() !== null ? 1 : 0 }}
          onLoad={({ size }) => {
            if (size.height === 0) return;
            shapes.set(layer(), size.width / size.height);
            if (layer() === first()) aspect.set(size.width / size.height);
          }}
        />
      )}
    </Each>
  );
}

/** What tells two faces apart: one that stays through several lines is not drawn anew. */
export const faceKey = ({ character, expression, layers }: FaceView): string => [character, expression, ...layers].join("|");

/** The square with the face of who speaks: a picture of its own, or the part of their sprite where it is. */
export function Face(props: FaceProps) {
  const { layers, cut, character, expression } = props.face;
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
        <FacePicture layers={layers.map((layer) => props.player.url(layer))} cut={cut} size={props.size} />
      )}
    </View>
  );
}
