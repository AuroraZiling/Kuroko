import { type JSX, signal, Text, untracked, View } from "nsh";
import { Radio } from "nsh/base";
import type { Layer } from "kuroko-player-ui";

import { Closeup } from "../library/Closeup";
import { Stack } from "../library/Stack";
import type { CharacterCard } from "../native/types";
import { Icon, IconButton, RING } from "../ui";
import { t } from "../words";

export interface PictureOptionProps {
  /** What the script calls it. */
  name: string;
  shape: "face" | "scene" | "portrait";
  /** Whose face it is: it is seen from near by. */
  character?: CharacterCard;
  /** Where to load it from, from the lowest layer to the highest. None: it is still to be drawn. */
  layers: readonly Layer[];
  /** What it is to show. */
  description?: string | null;
  /** Nobody has to draw it: a model shows it. */
  played?: boolean;
  checked: boolean;
  /** The keyboard goes to it as it appears. */
  first?: boolean;
  /** Shows it as large as the window, and chooses nothing. */
  onPreview?: () => void;
  onChoose: () => void;
}

const SIZES = {
  face: { option: "w-19", picture: "h-20", words: "line-clamp-4" },
  portrait: { option: "w-26", picture: "h-24", words: "line-clamp-4" },
  scene: { option: "w-31", picture: "h-16.5", words: "line-clamp-3" },
} as const;

/** One picture of a `RadioGroup`. */
export function PictureOption(props: PictureOptionProps): JSX.Element {
  const drawn = () => props.layers.length > 0;
  const first = untracked(() => props.first);
  const hovered = signal(false);
  return (
    <View onMouseEnter={() => hovered.set(true)} onMouseLeave={() => hovered.set(false)}>
      <Radio
        ref={(view) => {
          if (first) queueMicrotask(() => view.focus());
        }}
        checked={props.checked}
        accessibilityLabel={`${props.name}${drawn() || props.played ? "" : t(", still to be drawn")}`}
        onChange={props.onChoose}
        class={`group gap-1 rounded-(--radius-card) p-1 transition-colors duration-120 hover:bg-hover active:bg-press checked:bg-chosen ${SIZES[props.shape].option} ${RING}`}
      >
        <View
          class={`overflow-hidden rounded-(--radius-control) border group-checked:border-accent ${SIZES[props.shape].picture} ${
            drawn() ? "border-border bg-muted" : `items-center justify-center p-1 ${props.played ? "border-border bg-muted" : "border-dashed border-input"}`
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
            <If when={props.shape === "scene"} else={<Closeup character={props.character} layers={props.layers} />}>
              <Stack layers={props.layers} fit="cover" at="center" />
            </If>
          </If>
        </View>
        <Text class="truncate text-center text-note text-muted-foreground group-checked:font-semibold group-checked:text-foreground">
          {props.name}
        </Text>
      </Radio>
      {/* One of them for the keyboard: there it goes through all the others. */}
      <If when={props.onPreview && (hovered() || props.checked) ? props.onPreview : undefined}>
        {(preview) => (
          <View class="absolute top-2 right-2 rounded-(--radius-control) bg-popover/90 shadow-sm">
            <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: props.name })} onPress={() => preview()()} />
          </View>
        )}
      </If>
    </View>
  );
}
