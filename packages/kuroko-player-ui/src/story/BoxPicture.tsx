import { Canvas, cleanup, Image, type PixelSize, signal, View } from "nsh";

import type { Player } from "../player";
import type { BoxImage } from "../runtime/protocol";

/** A stretch of a picture and where it goes: from, how much, to, how much. */
type Part = readonly [from: number, length: number, to: number, room: number];

/** The three parts of one side: its edges as wide as they are, and what is between them over the rest. */
export function parts(length: number, slice: number, room: number, edge: number): Part[] {
  const cut = Math.min(slice, Math.floor((length - 1) / 2));
  const kept = Math.min(edge, room / 2);
  const all: Part[] = [
    [0, cut, 0, kept],
    [cut, length - 2 * cut, kept, room - 2 * kept],
    [length - cut, cut, room - kept, kept],
  ];
  return all.filter(([, from, , to]) => from > 0 && to > 0);
}

/** How wide the edges of a picture are shown. */
export const edgeOf = (box: BoxImage | null | undefined) => (box ? (box.edge_px ?? box.slice_px) : 0);

/** A picture of the theme over the whole of its box, whose edges and corners keep their shape. */
export function BoxPicture(props: { player: Player; box: BoxImage }) {
  const src = props.player.url(props.box.image);
  const size = signal<PixelSize | null>(null);
  const failed = signal(false);
  let gone = false;
  cleanup(() => {
    gone = true;
  });
  if (props.box.slice_px > 0) {
    Image.getSize(src).then(
      (found) => gone || size.set(found),
      (error) => {
        console.error(`${props.box.image}:`, error);
        if (!gone) failed.set(true);
      },
    );
  }
  if (props.box.slice_px <= 0) return <Image src={src} class="pointer-events-none absolute inset-0 object-fill" accessibilityElementsHidden />;
  return (
    <If
      when={!failed()}
      else={<View class="pointer-events-none absolute inset-0 rounded-(--radius) bg-dialogue" />}
    >
      <Canvas
        class="pointer-events-none absolute inset-0"
        accessibilityElementsHidden
        draw={(cx, { width, height }) => {
          const picture = size();
          if (picture === null) return;
          const [slice, edge] = [props.box.slice_px, edgeOf(props.box)];
          // Two parts that meet within a pixel share it: added up they are whole there, and leave no line.
          cx.globalCompositeOperation = "lighter";
          for (const [sy, sh, y, h] of parts(picture.height, slice, height, edge)) {
            for (const [sx, sw, x, w] of parts(picture.width, slice, width, edge)) cx.drawImage(src, sx, sy, sw, sh, x, y, w, h);
          }
        }}
      />
    </If>
  );
}
