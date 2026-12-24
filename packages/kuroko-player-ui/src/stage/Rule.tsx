import { createAnimatedValue, Image, ShaderEffect, View } from "nsh";

import { RULE } from "./shaders";

/** A stage does not wait longer for the pictures of a change than this. */
const LATE_MS = 1500;

export interface RuleProps {
  /** The addresses of the next backdrop and of the gray picture that leads to it. */
  picture: string;
  mask: string;
  duration: number;
  width: number;
  height: number;
  /** The next backdrop covers the last. */
  onDone: () => void;
}

/** The next backdrop as it comes over the last where a gray picture is dark, and then where it is light. */
export function Rule(props: RuleProps) {
  const progress = createAnimatedValue(0);
  let missing = 2;
  const start = () => {
    clearTimeout(late);
    missing = 0;
    void progress.timing(1, { duration: props.duration, easing: "linear" }).then(() => props.onDone());
  };
  const late = setTimeout(start, LATE_MS);
  const loaded = () => {
    if (missing === 0) return;
    missing -= 1;
    if (missing === 0) start();
  };
  const picture = (src: string, left: number) => (
    <Image
      src={src}
      fadeDuration={0}
      class="absolute top-0 object-cover"
      style={{ left, width: props.width, height: props.height }}
      onLoad={loaded}
      onError={loaded}
    />
  );
  return (
    <View class="absolute inset-0 overflow-hidden">
      <ShaderEffect class="absolute left-0 top-0" source={RULE} progress={progress} style={{ width: props.width * 2, height: props.height }}>
        {picture(props.picture, 0)}
        {picture(props.mask, props.width)}
      </ShaderEffect>
    </View>
  );
}
