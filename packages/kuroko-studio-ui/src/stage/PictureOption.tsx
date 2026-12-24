import { Image, type JSX, Text, untracked, View } from "nsh";
import { Radio } from "nsh/base";

import { Icon, RING } from "../ui";
import { t } from "../words";

export interface PictureOptionProps {
  /** What the script calls it. */
  name: string;
  shape: "face" | "scene" | "portrait";
  /** Where to load it from, from the lowest layer to the highest. None: it is still to be drawn. */
  layers: readonly string[];
  /** What it is to show. */
  description?: string | null;
  checked: boolean;
  /** The keyboard goes to it as it appears. */
  first?: boolean;
  onChoose: () => void;
}

const SIZES = {
  face: { option: "w-19", picture: "h-20", words: "line-clamp-4" },
  portrait: { option: "w-25", picture: "h-28", words: "line-clamp-5" },
  scene: { option: "w-31", picture: "h-16.5", words: "line-clamp-3" },
} as const;

/** One picture of a `RadioGroup`. */
export function PictureOption(props: PictureOptionProps): JSX.Element {
  const drawn = () => props.layers.length > 0;
  const first = untracked(() => props.first);
  return (
    <Radio
      ref={(view) => {
        if (first) queueMicrotask(() => view.focus());
      }}
      checked={props.checked}
      accessibilityLabel={`${props.name}${drawn() ? "" : t(", still to be drawn")}`}
      onChange={props.onChoose}
      class={`group gap-1 rounded-(--radius-card) p-1 transition-colors duration-120 hover:bg-hover active:bg-press checked:bg-chosen ${SIZES[props.shape].option} ${RING}`}
    >
      <View
        class={`overflow-hidden rounded-(--radius-control) border group-checked:border-accent ${SIZES[props.shape].picture} ${
          drawn() ? "border-border bg-muted" : "items-center justify-center border-dashed border-input p-1"
        }`}
      >
        <If
          when={drawn()}
          else={
            <If
              when={props.description}
              else={<Icon name={props.shape === "scene" ? "image" : "person"} class="tint-faint" />}
            >
              {(description) => <Text class={`text-center text-note text-muted-foreground ${SIZES[props.shape].words}`}>{description()}</Text>}
            </If>
          }
        >
          <Each of={props.layers as string[]} key={(layer) => layer}>
            {(layer) => (
              // A face is at the top of a standing figure.
              <Image src={layer()} class={`absolute inset-0 object-cover ${props.shape === "scene" ? "" : "object-top"}`} />
            )}
          </Each>
        </If>
      </View>
      <Text class="truncate text-center text-note text-muted-foreground group-checked:font-semibold group-checked:text-foreground">
        {props.name}
      </Text>
    </Radio>
  );
}
