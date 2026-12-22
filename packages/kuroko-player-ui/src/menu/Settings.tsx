import { type JSX, platform, Scroll, Text, View } from "nsh";
import { currentWindow } from "nsh/desktop";

import type { Player } from "../player";
import type { Preferences } from "../runtime/protocol";
import { FrameContext, Slider, Switch } from "../ui";

/** The right end of the text speed: everything at once. */
const INSTANT = 125;
const percent = (value: number) => `${Math.round(value)}%`;

function Section(props: { title: string; children: JSX.Element }) {
  return (
    <View class="gap-2" role="group" accessibilityLabel={props.title}>
      <Text class="text-sm font-semibold text-muted-foreground">{props.title}</Text>
      <View class="gap-1 rounded-(--radius-lg) border border-border bg-card px-5 py-3">{props.children}</View>
    </View>
  );
}

type VolumeKey = "master_volume" | "bgm_volume" | "bgs_volume" | "se_volume" | "voice_volume";

const VOLUMES: readonly { key: VolumeKey; label: string }[] = [
  { key: "master_volume", label: "Overall" },
  { key: "bgm_volume", label: "Music" },
  { key: "bgs_volume", label: "Ambience" },
  { key: "se_volume", label: "Sound effects" },
  { key: "voice_volume", label: "Voices" },
];

export function Settings(props: { player: Player; ownWindow: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  const preferences = () => player.preferences();
  const change = (change: Partial<Preferences>) => player.setPreferences(change);
  const { cast, voiced } = player.game();

  const volume = (label: string, value: () => number, set: (value: number) => void) => (
    <Slider label={label} value={Math.round(value() * 100)} step={5} format={percent} onChange={(v) => set(v / 100)} />
  );
  const voice = (id: string) => preferences().voices[id] ?? { volume: 1, muted: false };

  const reading = (
    <Section title="Reading">
      <Slider
        label="Text speed"
        value={preferences().text_speed === 0 ? INSTANT : preferences().text_speed}
        min={10}
        max={INSTANT}
        step={5}
        format={(value) => (value >= INSTANT ? "At once" : `${value}/s`)}
        onChange={(value) => change({ text_speed: value >= INSTANT ? 0 : value })}
      />
      <Slider
        label="Pause in auto mode"
        value={preferences().auto_delay_ms / 1000}
        min={0}
        max={6}
        step={0.5}
        format={(value) => `${value.toFixed(1)} s`}
        onChange={(value) => change({ auto_delay_ms: value * 1000 })}
      />
      <Switch
        label="Skip unread text"
        hint="Skipping does not stop at lines you have not read."
        checked={preferences().skip_unread}
        onChange={(skip_unread) => change({ skip_unread })}
      />
    </Section>
  );

  const display = () => {
    const window = currentWindow();
    const full = () => window.state()?.mode === "fullScreen";
    return (
      <Section title="Display">
        <Switch label="Full screen" checked={full()} onChange={(on) => window.setMode(on ? "fullScreen" : "normal")} />
      </Section>
    );
  };

  const sound = (
    <Section title="Sound">
      {VOLUMES.filter(({ key }) => voiced || key !== "voice_volume").map(({ key, label }) =>
        volume(label, () => preferences()[key], (value) => change({ [key]: value })),
      )}
      {voiced && (
        <Switch
          label="Advancing stops the voice"
          hint="Off: a line is heard to its end."
          checked={preferences().voice_interrupt ?? player.voiceInterrupt}
          onChange={(voice_interrupt) => change({ voice_interrupt })}
        />
      )}
    </Section>
  );

  const voices = voiced && cast.length > 0 && (
    <Section title="Voices by character">
      {cast.map(({ id, name }) =>
        volume(
          name,
          () => (voice(id).muted ? 0 : voice(id).volume),
          (value) => change({ voices: { ...preferences().voices, [id]: { volume: value, muted: value === 0 } } }),
        ),
      )}
    </Section>
  );

  return (
    <Scroll class="flex-1" contentClass="pb-6">
      <View class={frame().compact ? "gap-6" : "flex-row gap-6"}>
        <View class={frame().compact ? "gap-6" : "flex-1 gap-6"}>
          {reading}
          {props.ownWindow && platform.desktop && display()}
        </View>
        <View class={frame().compact ? "gap-6" : "flex-1 gap-6"}>
          {sound}
          {voices}
        </View>
      </View>
    </Scroll>
  );
}
