import { Image, type Signal, signal, untracked } from "nsh";

/** A picture that lies over others. */
export interface Layer {
  /** Where it is loaded from. */
  url: string;
  /** Where its left and its top are on the lowest one, in pixels of that. Without it, it lies over the whole. */
  offset?: readonly [number, number] | null;
}

interface Size {
  width: number;
  height: number;
}

/** How large the pictures that were shown are: one that comes back is in its place at once. */
const sizes = new Map<string, Signal<Size | null>>();

function known(url: string): Signal<Size | null> {
  let size = sizes.get(url);
  if (size === undefined) sizes.set(url, (size = signal<Size | null>(null)));
  return size;
}

/** How large a picture is in its file, or `null` until it was shown once. */
export const sizeOf = (url: string): Size | null => known(url)();

/** Layers with the places a snapshot has for them. */
export const layered = (files: readonly string[], offsets: readonly (Layer["offset"])[] | undefined, url: (file: string) => string): Layer[] =>
  files.map((file, i) => ({ url: url(file), offset: offsets?.[i] ?? null }));

/** What tells one layer of a stack from another. */
export const layerKey = ({ url, offset }: Layer): string => (offset ? `${url}@${offset.join()}` : url);

export interface LayersProps {
  /** From the back to the front. */
  layers: readonly Layer[];
  /** Only their shape, in this color. */
  tint?: string;
  /** Hears how large the lowest one is. */
  onSize?: (size: Size) => void;
}

/** Pictures over each other in a box of the shape of the lowest one, each at its place. */
export function Layers(props: LayersProps) {
  const lowest = () => props.layers[0]?.url ?? "";
  const place = ({ url, offset }: Layer) => {
    if (!offset) return { left: 0, top: 0, width: "100%", height: "100%" } as const;
    const [whole, own] = [sizeOf(lowest()), sizeOf(url)];
    // Before both are known nobody can say where it is.
    if (whole === null || own === null) return { left: 0, top: 0, width: "100%", height: "100%", opacity: 0 } as const;
    const part = (length: number, all: number) => `${(length / all) * 100}%` as const;
    return {
      left: part(offset[0], whole.width),
      top: part(offset[1], whole.height),
      width: part(own.width, whole.width),
      height: part(own.height, whole.height),
      opacity: 1,
    } as const;
  };
  return (
    // One that is moved stays the picture it is.
    <Each of={props.layers as Layer[]} key={({ url }, index) => `${index} ${url}`}>
      {(layer) => (
        <Image
          src={layer().url}
          fadeDuration={0}
          class="absolute"
          style={{ objectFit: "contain", objectPosition: "bottom", tintColor: props.tint, ...place(layer()) }}
          onLoad={({ size }) => {
            if (size.height === 0) return;
            const { url } = untracked(layer);
            if (untracked(known(url)) === null) known(url).set(size);
            if (url === untracked(lowest)) props.onSize?.(size);
          }}
        />
      )}
    </Each>
  );
}
