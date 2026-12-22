import { signal, Text, Video, View } from "nsh";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { VideoBeat } from "../runtime/protocol";
import type { Rect } from "../stage/StageRenderer";

/** Between hearing 0 and 100, as the mixer does it. */
const amplitude = (volume: number) => volume * volume;

/** A video that the story waits for. It fills the stage. */
export function VideoScreen(props: { player: Player; rect: Rect }) {
  const { player } = props;
  const video = () => {
    const beat = player.view()?.beat;
    return beat?.type === "video" && !player.staging() ? beat : null;
  };
  const loud = () => amplitude(player.preferences().master_volume) * amplitude(player.preferences().bgm_volume);
  const screen = (beat: VideoBeat) => {
    const failed = signal<string | null>(null);
    return (
      <If
        when={beat.path !== null && failed() === null}
        else={
          <View class="flex-1 items-center justify-center gap-2">
            <Text class="text-xl font-semibold text-stage-foreground">{beat.key}</Text>
            <Text class="text-base text-stage-foreground/60">{failed() ?? t("stage.video")}</Text>
          </View>
        }
      >
        <Video
          src={player.url(beat.path!)}
          paused={player.page() !== null || player.question() !== null}
          volume={loud()}
          class="absolute inset-0"
          style={{ objectFit: "contain" }}
          onEnd={() => video() === beat && player.videoEnded()}
          onError={({ message }) => {
            failed.set(message);
            setTimeout(() => video() === beat && player.videoEnded(), 2000);
          }}
        />
      </If>
    );
  };
  return (
    <Each of={video() ? [video()!] : []} key={(beat) => beat}>
      {(beat) => (
        <View
          class="pointer-events-none absolute bg-stage"
          style={{ left: props.rect.x, top: props.rect.y, width: props.rect.width, height: props.rect.height }}
        >
          {screen(beat())}
        </View>
      )}
    </Each>
  );
}
