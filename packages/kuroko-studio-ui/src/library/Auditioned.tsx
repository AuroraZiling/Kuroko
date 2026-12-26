import { computed, type JSX, Text, View } from "nsh";
import { Slider } from "nsh/base";

import { split } from "../files";
import { settings } from "../settings";
import type { Studio } from "../studio";
import { Button, IconButton } from "../ui";
import { phrases } from "../wording";
import { t } from "../words";
import { hear, soundIn, voiced } from "./hearing";
import { type FileKind, FILES, spaced } from "./items";
import { Time } from "./Transport";

/**
 * What is heard by itself, with everything to steer it, below the panes. It is there for as long as something is heard,
 * whatever the lists show meanwhile, so that there is always a way to silence.
 */
export function Auditioned(props: { studio: Studio }): JSX.Element {
  return <If when={props.studio.listener.heard()}>{(file) => <Strip studio={props.studio} file={file()} />}</If>;
}

const outside = (file: string) => file.startsWith("/") || /^[a-z]:/i.test(file);

function Strip(props: { studio: Studio; file: string }): JSX.Element {
  const { studio } = props;
  const { listener } = studio;
  const sound = () => soundIn(studio, props.file);
  const kind = () => (sound()?.kind ?? "voice") as FileKind;
  const name = () => (sound() === undefined ? split(props.file).name : spaced(sound()!.key));
  const line = computed(() => (kind() === "voice" && sound() !== undefined ? voiced(studio, sound()!.key) : null));
  const about = () => {
    // A file that is only tried is somewhere else on the computer.
    if (sound() === undefined && outside(props.file)) return t("Not in the game yet");
    const said = line();
    return said === null ? t(FILES[kind()].title) : phrases([said.who, `“${said.words}”`]);
  };
  const turn = (by: 1 | -1) => {
    const next = listener.beside(by);
    const there = next === null ? undefined : soundIn(studio, next);
    if (there !== undefined) hear(studio, { kind: there.kind as FileKind, key: there.key }, { again: true });
    else if (next !== null) listener.play(next);
  };
  const goes = () => listener.beside(1) !== null || listener.beside(-1) !== null;
  const loud = () => (listener.muted() ? 0 : Math.round(listener.volume() * 100));
  return (
    <View
      testID="heard"
      role="group"
      accessibilityLabel={t("What is heard")}
      class="h-13 flex-row items-center gap-1 border-t border-border bg-popover px-3"
    >
      <IconButton
        icon={listener.paused() ? "play" : "pause"}
        label={listener.paused() ? t("Go on") : t("Pause")}
        placement="top"
        onPress={() => listener.pause(!listener.paused())}
      />
      <IconButton icon="stop" label={t("Stop")} placement="top" onPress={() => listener.stop()} />
      <If when={goes()}>
        <IconButton icon="previous" label={t("The one before")} placement="top" disabled={listener.beside(-1) === null} onPress={() => turn(-1)} />
        <IconButton icon="next" label={t("The next one")} placement="top" disabled={listener.beside(1) === null} onPress={() => turn(1)} />
      </If>
      <View class="ml-1 w-52 min-w-24 shrink">
        <Text accessibilityLiveRegion="polite" class="truncate text-body font-medium text-popover-foreground">{name()}</Text>
        <Text testID="heard-about" class="truncate text-note text-faint">{about()}</Text>
      </View>
      <Time
        class="min-w-40 flex-1"
        label={t("Where in %{name} it is", { name: name() })}
        position={listener.position()}
        whole={listener.whole()}
        loop={listener.repeats() ? listener.loop() : null}
        onSeek={(to) => listener.seek(to)}
      />
      <If when={listener.loop()}>
        <Button size="sm" variant="ghost" hint={t("Plays the last seconds of what repeats, and on from its start")} onPress={() => listener.seam()}>{t("Hear the seam")}</Button>
      </If>
      <If when={kind() === "se"}>
        <IconButton icon="restart" label={t("Once more from the start")} placement="top" onPress={() => listener.again()} />
      </If>
      <IconButton
        icon="repeat"
        label={listener.repeats() ? t("Play it to its end") : t("Repeat it")}
        pressed={listener.repeats()}
        placement="top"
        onPress={() => listener.repeat(!listener.repeats())}
      />
      <If when={kind() === "bgs" || kind() === "se"}>
        <IconButton
          icon="layers"
          label={
            !settings().sound
              ? t("The rehearsal is muted. Its sound is switched on above the stage")
              : listener.mixed()
                ? t("Hear it alone")
                : t("Hear it together with the rehearsal")
          }
          pressed={listener.mixed()}
          disabled={!settings().sound || !studio.staged()}
          placement="top"
          onPress={() => listener.mixed.update((on) => !on)}
        />
      </If>
      <IconButton
        icon={listener.muted() ? "mute" : "sound"}
        label={listener.muted() ? t("Hear it again") : t("Mute it")}
        pressed={listener.muted()}
        placement="top"
        onPress={() => listener.mute(!listener.muted())}
      />
      <Slider
        accessibilityLabel={t("How loud it is heard here. The game stays as it is")}
        value={loud()}
        min={0}
        max={100}
        step={1}
        onChange={({ value }) => typeof value === "number" && listener.setVolume(value / 100)}
        class="w-20"
        trackClass="h-9 justify-center"
        indicatorClass="h-1 rounded-full bg-input"
        rangeClass="rounded-full bg-faint"
        thumbClass="size-3.5 rounded-full border border-input bg-thumb shadow-sm focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
      />
    </View>
  );
}
