import { signal, View } from "nsh";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import { StageRenderer } from "../stage/StageRenderer";
import { BoxPicture, edgeOf } from "../story/BoxPicture";
import { wordsLook } from "../story/look";
import { RichText } from "../story/RichText";
import { surfaceOf } from "../theme";
import { TitleBackdrop } from "./Title";

/** A line as the story will show it, over the picture the player came from. */
export function Sample(props: { player: Player }) {
  const { player } = props;
  const room = signal({ width: 0, height: 0 });
  const theme = () => player.game().theme;
  const picture = () => theme().boxes.dialogue;
  const look = () => surfaceOf(theme(), player.preferences().box_opacity);
  const stage = () => player.stage()?.snapshot;
  /** The picture covers all of it. Large words make it higher than the stage is. */
  const size = () => {
    const across = (stage()?.width ?? 16) / (stage()?.height ?? 9);
    const width = Math.max(room().width, room().height * across);
    return { width, height: width / across };
  };
  return (
    <View
      accessible
      accessibilityLabel={t("settings.sample")}
      class="pointer-events-none my-2 min-h-32 justify-end overflow-hidden rounded-(--radius) bg-stage p-3"
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0}>
        {/* The foot of the picture, where the words of the story are. */}
        <View class="absolute bottom-0" style={{ ...size(), left: (room().width - size().width) / 2 }}>
          <If when={stage()} else={<TitleBackdrop player={player} />}>
            {(snapshot) => (
              <StageRenderer
                state={{ snapshot: snapshot(), cues: [], instant: true }}
                url={player.url}
                width={size().width}
                height={size().height}
                programs={player.game().effects}
                paused
              />
            )}
          </If>
        </View>
      </If>
      <View
        class={`border px-5 py-3 ${picture() ? "border-transparent" : `rounded-(--radius) ${look().class}`}`}
        style={picture() ? { padding: edgeOf(picture()) + 8 } : look().style}
      >
        <If when={picture()}>
          {(box) => (
            <View class="absolute inset-0" style={{ opacity: player.preferences().box_opacity }}>
              <BoxPicture player={player} box={box()} />
            </View>
          )}
        </If>
        <Each of={[t("settings.sample")]} key={(text) => text}>
          {(text) => (
            <RichText
              runs={[{ text: text() }]}
              size={theme().dialogue_font_size * player.textScale}
              lineHeight={theme().line_height}
              color="text-dialogue-foreground"
              look={wordsLook(player)}
            />
          )}
        </Each>
      </View>
    </View>
  );
}
