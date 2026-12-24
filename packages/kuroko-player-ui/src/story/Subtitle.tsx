import { View } from "nsh";

import type { TextRun } from "../runtime/protocol";
import { plain } from "../text";
import { RichText, type TextLook } from "./RichText";

export interface SubtitleProps {
  /** None where there is no second language, or nothing in it. */
  runs: readonly TextRun[] | undefined;
  /** The size of the text it stands under. */
  size: number;
  /** Its color, as a `text-*` class. */
  color?: string;
  class?: string;
  look?: TextLook;
  /** As `RichText` takes it. */
  onTerm?: (key: string, shown: boolean) => void;
}

/** The same words in the player's second language: whole at once, and quieter than the first. */
export function Subtitle(props: SubtitleProps) {
  return (
    <If when={props.runs}>
      {(runs) => (
        <View class="pt-1" accessible accessibilityLabel={plain(runs())}>
          <RichText
            runs={runs()}
            size={Math.max(14, props.size * 0.72)}
            lineHeight={1.45}
            color={props.color ?? "text-dialogue-muted"}
            class={props.class}
            look={props.look}
            onTerm={props.onTerm}
          />
        </View>
      )}
    </If>
  );
}
