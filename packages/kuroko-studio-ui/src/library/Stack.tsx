import { Image, type JSX, signal, View } from "nsh";
import { type Layer, layerKey, Layers, sizeOf } from "kuroko-player-ui";

export interface StackProps {
  /** From the back to the front. */
  layers: readonly Layer[];
  /** Whether it fills its box or all of it is seen. */
  fit: "cover" | "contain";
  /** What of it is seen, or where it lies. A face is at the top of a standing figure. */
  at?: "top" | "center" | "bottom";
}

/** Pictures over each other that fill the view around them, as one picture would. */
export function Stack(props: StackProps): JSX.Element {
  const at = () => props.at ?? "center";
  return (
    <If
      when={props.layers.some(({ offset }) => offset)}
      else={
        <Each of={props.layers as Layer[]} key={layerKey}>
          {(layer) => <Image src={layer().url} class="absolute inset-0" style={{ objectFit: props.fit, objectPosition: at() }} />}
        </Each>
      }
    >
      <Placed layers={props.layers} fit={props.fit} at={at()} />
    </If>
  );
}

interface Size {
  width: number;
  height: number;
}

/** Where a picture of this size lies in a box. */
export function fitted(size: Size, around: Size, { fit, at }: Pick<StackProps, "fit" | "at">): Size & { left: number; top: number } {
  const [wide, high] = [around.width / size.width, around.height / size.height];
  const scale = fit === "cover" ? Math.max(wide, high) : Math.min(wide, high);
  const [width, height] = [size.width * scale, size.height * scale];
  const free = around.height - height;
  return { left: (around.width - width) / 2, top: at === "top" ? 0 : at === "bottom" ? free : free / 2, width, height };
}

/** The same for layers that are smaller than the lowest: the box of that one is worked out. */
function Placed(props: StackProps): JSX.Element {
  const box = signal<Size | null>(null);
  const place = () => {
    const [around, size] = [box(), sizeOf(props.layers[0]?.url ?? "")];
    if (around === null || size === null) return { left: 0, top: 0, width: 1, height: 1, opacity: 0 };
    return { ...fitted(size, around, props), opacity: 1 };
  };
  return (
    <View class="absolute inset-0" onLayout={({ bounds }) => box.set({ width: bounds.size.width, height: bounds.size.height })}>
      <View class="absolute" style={place()}>
        <Layers layers={props.layers} />
      </View>
    </View>
  );
}
