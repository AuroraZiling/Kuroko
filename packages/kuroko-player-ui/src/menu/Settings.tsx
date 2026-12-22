import { type JSX, platform, Scroll, Text, View } from "nsh";
import { currentWindow } from "nsh/desktop";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { Preferences } from "../runtime/protocol";
import { Choice, FrameContext, Slider, Switch } from "../ui";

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

const VOLUMES: readonly VolumeKey[] = ["master_volume", "bgm_volume", "bgs_volume", "se_volume", "voice_volume"];
/** The second language of a player who reads one. */
const NONE = "";

export function Settings(props: { player: Player; ownWindow: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  const preferences = () => player.preferences();
  const change = (change: Partial<Preferences>) => player.setPreferences(change);
  const { cast, voiced, languages } = player.game();

  const volume = (label: () => string, value: () => number, set: (value: number) => void) => (
    <Slider label={label()} value={Math.round(value() * 100)} step={5} format={percent} onChange={(v) => set(v / 100)} />
  );
  const voice = (id: string) => preferences().voices[id] ?? { volume: 1, muted: false };

  const language = () => player.game().language;
  const others = () => languages.filter(({ tag }) => tag !== language());
  const second = () => others().find(({ tag }) => tag === preferences().subtitles)?.tag ?? NONE;
  const speech = languages.length > 1 && (
    <Section title={t("settings.language")}>
      <Choice
        label={t("settings.readIn")}
        options={languages.map(({ tag, name }) => ({ value: tag, title: name }))}
        value={language()}
        onChange={(language) => change({ language })}
      />
      <Choice
        label={t("settings.alsoShow")}
        options={[{ value: NONE, title: t("settings.none") }, ...others().map(({ tag, name }) => ({ value: tag, title: name }))]}
        value={second()}
        onChange={(tag) => change({ subtitles: tag === NONE ? null : tag })}
      />
    </Section>
  );

  const reading = (
    <Section title={t("settings.reading")}>
      <Slider
        label={t("settings.speed")}
        value={preferences().text_speed === 0 ? INSTANT : preferences().text_speed}
        min={10}
        max={INSTANT}
        step={5}
        format={(value) => (value >= INSTANT ? t("settings.atOnce") : t("settings.perSecond", { count: value }))}
        onChange={(value) => change({ text_speed: value >= INSTANT ? 0 : value })}
      />
      <Slider
        label={t("settings.pause")}
        value={preferences().auto_delay_ms / 1000}
        min={0}
        max={6}
        step={0.5}
        format={(value) => t("settings.seconds", { count: value.toFixed(1) })}
        onChange={(value) => change({ auto_delay_ms: value * 1000 })}
      />
      <Switch
        label={t("settings.unread")}
        hint={t("settings.unreadHint")}
        checked={preferences().skip_unread}
        onChange={(skip_unread) => change({ skip_unread })}
      />
    </Section>
  );

  const display = () => {
    const window = currentWindow();
    const full = () => window.state()?.mode === "fullScreen";
    return (
      <Section title={t("settings.display")}>
        <Switch label={t("settings.fullScreen")} checked={full()} onChange={(on) => window.setMode(on ? "fullScreen" : "normal")} />
      </Section>
    );
  };

  const sound = (
    <Section title={t("settings.sound")}>
      {VOLUMES.filter((key) => voiced || key !== "voice_volume").map((key) =>
        volume(() => t(`settings.${key}`), () => preferences()[key], (value) => change({ [key]: value })),
      )}
      {voiced && (
        <Switch
          label={t("settings.interrupt")}
          hint={t("settings.interruptHint")}
          checked={preferences().voice_interrupt ?? player.voiceInterrupt}
          onChange={(voice_interrupt) => change({ voice_interrupt })}
        />
      )}
    </Section>
  );

  const voices = voiced && cast.length > 0 && (
    <Section title={t("settings.characters")}>
      {cast.map(({ id }, at) =>
        volume(
          () => player.game().cast[at]!.name,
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
          {speech}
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
