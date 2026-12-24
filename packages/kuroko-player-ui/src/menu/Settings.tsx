import { type JSX, platform, Scroll, signal, Text, View } from "nsh";
import { currentWindow } from "nsh/desktop";
import { t } from "nsh/i18n";

import { familyOf, fontName } from "../fonts";
import { isFree, type KeyAction, type KeyEntry, keyName, keyOf, shares, withKey } from "../keys";
import { buttonOf, isFixed, PAD_ACTIONS, type PadButton, signOf, withButton } from "../pad/buttons";
import { PadContext } from "../pad/pad";
import type { Player } from "../player";
import type { Preferences } from "../runtime/protocol";
import { HAS_WINDOWS } from "../system";
import { Button, ButtonField, Choice, FrameContext, KeyField, Slider, Switch } from "../ui";
import { canUpdate, checkForUpdates } from "../updates";
import { sameLanguage } from "../voicing/source";
import { Sample } from "./Sample";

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

type VolumeKey = "master_volume" | "bgm_volume" | "bgs_volume" | "se_volume" | "voice_volume" | "interface_volume";

const VOLUMES: readonly VolumeKey[] = ["master_volume", "bgm_volume", "bgs_volume", "se_volume", "voice_volume", "interface_volume"];
/** The choice of no second language, and of the theme's own font. */
const NONE = "";
/** What a player calls the fonts that every system has. */
const FONTS = { sans: "settings.sans", serif: "settings.serif", mono: "settings.mono" } as const;

/** The time for a choice, as multiples of the script's; 0 is as long as they like. */
const TIMES = [1, 2, 4, 0] as const;

/** The heights a window can have, for a stage that fills it. */
const HEIGHTS = [720, 900, 1080, 1440, 1800, 2160];

/** The size of the window, and whether it fills the screen. The system keeps both for the next time. */
function Display(props: { player: Player }) {
  const window = currentWindow();
  const full = () => window.state()?.mode === "fullScreen";
  const { stage } = props.player.game();
  const sizes = () => {
    const state = window.state();
    const room = state?.display?.visibleBounds.size;
    if (!state || !room) return [];
    const [width, height] = [state.bounds.size.width - state.contentBounds.size.width, state.bounds.size.height - state.contentBounds.size.height];
    return HEIGHTS.map((high) => ({ width: Math.round((high * stage.width) / stage.height), height: high }))
      .filter((size) => size.width + width <= room.width && size.height + height <= room.height)
      .map((size) => ({ ...size, frame: { width: size.width + width, height: size.height + height } }));
  };
  const now = () => {
    const size = window.state()?.contentBounds.size;
    const near = (a: number, b: number) => Math.abs(a - b) < 1.5;
    return full() ? undefined : sizes().find(({ width, height }) => size && near(width, size.width) && near(height, size.height));
  };
  return (
    <Section title={t("settings.display")}>
      <If when={sizes().length > 1}>
        <Choice
          label={t("settings.window")}
          options={sizes().map(({ width, height }) => ({ value: String(height), title: `${width} × ${height}` }))}
          value={String(now()?.height ?? "")}
          onChange={(value) => {
            const size = sizes().find(({ height }) => String(height) === value);
            if (size === undefined) return;
            window.setMode("normal");
            window.setBounds({ size: size.frame });
            window.center();
          }}
        />
      </If>
      <Switch label={t("settings.fullScreen")} checked={full()} onChange={(on) => window.setMode(on ? "fullScreen" : "normal")} />
    </Section>
  );
}

/** What each key does, and which. */
function Keys(props: { player: Player }) {
  const { player } = props;
  const preferences = () => player.preferences();
  const entries = player.keys();
  /** The key that was not taken, and by what. */
  const refused = signal<{ entry: KeyEntry; key: string } | null>(null);
  const change = (entry: KeyEntry, key: string) => {
    if (key !== "" && !isFree(key)) {
      refused.set({ entry, key });
      return;
    }
    refused.set(null);
    player.setPreferences({ keys: withKey(preferences(), entry, key) });
  };
  const warning = (entry: KeyEntry) => {
    const not = refused();
    if (not?.entry === entry) return t("settings.keyKept", { key: keyName(not.key) });
    const others = shares(preferences(), entry, entries);
    return others.length > 0 ? t("settings.keyShared", { actions: others.map((other) => t(`keys.${other}`)).join(", ") }) : undefined;
  };
  return (
    <Section title={t("settings.keys")}>
      <Text class="py-1 text-sm text-muted-foreground">{t("settings.keysHint")}</Text>
      {entries.map((entry) => (
        <KeyField
          label={t(`keys.${entry.action}`)}
          value={keyOf(preferences(), entry)}
          placeholder={t("settings.noKey")}
          warning={warning(entry)}
          onChange={(key) => change(entry, key)}
        />
      ))}
      <Button
        variant="secondary"
        size="sm"
        icon="rewind"
        class="my-2 self-start"
        disabled={Object.keys(preferences().keys).length === 0}
        onPress={() => {
          refused.set(null);
          player.setPreferences({ keys: {} });
        }}
      >
        {t("settings.keysReset")}
      </Button>
    </Section>
  );
}

/** Whether a voice reads aloud, whose it is, and how fast. */
function ReadAloud(props: { player: Player }) {
  const { player } = props;
  const { voicing } = player;
  const preferences = () => player.preferences().self_voicing;
  const change = (more: Partial<Preferences["self_voicing"]>) => player.setPreferences({ self_voicing: { ...preferences(), ...more } });
  const voices = () => (voicing.voices() ?? []).filter(({ language }) => sameLanguage(language, player.game().language));
  return (
    <>
      <Switch
        label={t("settings.voicing")}
        hint={voicing.voices() === null ? t("settings.voicingNone") : t("settings.voicingHint")}
        checked={preferences().on}
        onChange={() => void player.toggleVoicing()}
      />
      <If when={preferences().on}>
        <If when={voices().length > 1}>
          <Choice
            label={t("settings.voicingVoice")}
            options={[{ value: NONE, title: t("settings.voicingOwn") }, ...voices().map(({ id, name }) => ({ value: id, title: name }))]}
            value={voices().find(({ id }) => id === preferences().voice)?.id ?? NONE}
            onChange={(voice) => change({ voice: voice === NONE ? null : voice })}
          />
        </If>
        <Slider
          label={t("settings.voicingSpeed")}
          value={Math.round(preferences().speed * 100)}
          min={50}
          max={300}
          step={10}
          format={percent}
          onChange={(value) => change({ speed: value / 100 })}
        />
      </If>
    </>
  );
}

/** What each button of the controller does, and which. */
function Buttons(props: { player: Player }) {
  const { player } = props;
  const pad = PadContext();
  const preferences = () => player.preferences();
  const used = player.keys().map(({ action }) => action);
  const actions = PAD_ACTIONS.filter((action) => used.includes(action));
  /** The button that was not taken. */
  const refused = signal<{ action: KeyAction; button: PadButton } | null>(null);
  const change = (action: KeyAction, button: PadButton) => {
    refused.set(isFixed(button) ? { action, button } : null);
    if (!isFixed(button)) player.setPreferences({ buttons: withButton(preferences(), action, button) });
  };
  const warning = (action: KeyAction) => {
    const not = refused();
    const sign = not?.action === action ? signOf(pad?.family() ?? "xbox", not.button) : null;
    return sign === null ? undefined : t("settings.keyKept", { key: sign.words });
  };
  return (
    <Section title={t("settings.buttons")}>
      <Text class="py-1 text-sm text-muted-foreground">{t("settings.buttonsHint")}</Text>
      {actions.map((action) => (
        <ButtonField
          label={t(`keys.${action}`)}
          value={buttonOf(preferences(), action)}
          placeholder={t("settings.noButton")}
          warning={warning(action)}
          onChange={(button) => change(action, button)}
        />
      ))}
      <Button
        variant="secondary"
        size="sm"
        icon="rewind"
        class="my-2 self-start"
        disabled={Object.keys(preferences().buttons).length === 0}
        onPress={() => {
          refused.set(null);
          player.setPreferences({ buttons: {} });
        }}
      >
        {t("settings.buttonsReset")}
      </Button>
    </Section>
  );
}

/** Which version of the game this is, and what lies beside it. */
function About(props: { player: Player }) {
  const { player } = props;
  const { version, packs } = player.game();
  return (
    <Section title={t("settings.about")}>
      <View class="min-h-11 flex-row items-center justify-between gap-4">
        <Text class="shrink text-base text-foreground">{t("settings.version", { version })}</Text>
        {canUpdate(player) && (
          <Button variant="secondary" onPress={() => void checkForUpdates(player)}>
            {t("settings.checkForUpdates")}
          </Button>
        )}
      </View>
      {packs.map(({ title, version, problem }) => (
        <View class="gap-0.5 border-t border-border py-2.5">
          <Text class="text-base text-foreground">{version === null ? title : t("settings.pack", { title, version })}</Text>
          <Text class="text-sm text-muted-foreground">{t(problem === null ? "settings.packUsed" : `settings.pack.${problem.kind}`)}</Text>
        </View>
      ))}
    </Section>
  );
}

export function Settings(props: { player: Player; ownWindow: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  const preferences = () => player.preferences();
  const change = (change: Partial<Preferences>) => player.setPreferences(change);
  const { cast, voiced, languages, theme, timed } = player.game();
  const sounds = Object.keys(theme.sounds).length > 0;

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
      <Switch
        label={t("settings.skipAfter")}
        hint={t("settings.skipAfterHint")}
        checked={preferences().skip_after_choice}
        onChange={(skip_after_choice) => change({ skip_after_choice })}
      />
      <Switch
        label={t("settings.autosave")}
        hint={t("settings.autosaveHint")}
        checked={preferences().autosave}
        onChange={(autosave) => change({ autosave })}
      />
      {timed && (
        <Choice
          label={t("settings.choiceTime")}
          options={TIMES.map((time) => ({ value: String(time), title: t(`settings.choiceTime.${time}`) }))}
          value={String(preferences().choice_time)}
          onChange={(time) => change({ choice_time: Number(time) })}
        />
      )}
      {player.voicing.there && <ReadAloud player={player} />}
    </Section>
  );

  const fontTitle = (font: string) => (font in FONTS ? t(FONTS[font as keyof typeof FONTS]) : fontName(font));
  const text = (
    <Section title={t("settings.text")}>
      <Sample player={player} />
      <Slider
        label={t("settings.size")}
        value={Math.round(preferences().text_scale * 100)}
        min={75}
        max={200}
        step={5}
        format={percent}
        onChange={(value) => change({ text_scale: value / 100 })}
      />
      {theme.reader_fonts.length > 0 && (
        <Choice
          label={t("settings.font")}
          options={[
            { value: NONE, title: t("settings.ownFont") },
            ...theme.reader_fonts.map((font) => ({ value: font, title: fontTitle(font), font: familyOf(font) })),
          ]}
          value={player.readerFont ?? NONE}
          onChange={(font) => change({ font: font === NONE ? null : font })}
        />
      )}
      <Slider
        label={t("settings.box")}
        value={Math.round(preferences().box_opacity * 100)}
        step={5}
        format={percent}
        onChange={(value) => change({ box_opacity: value / 100 })}
      />
    </Section>
  );

  const heard = (key: VolumeKey) => (key === "voice_volume" ? voiced : key !== "interface_volume" || sounds);
  const sound = (
    <Section title={t("settings.sound")}>
      {VOLUMES.filter(heard).map((key) =>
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
          {text}
          {reading}
          {props.ownWindow && HAS_WINDOWS && <Display player={player} />}
          {props.ownWindow && (canUpdate(player) || player.game().packs.length > 0) && <About player={player} />}
        </View>
        <View class={frame().compact ? "gap-6" : "flex-1 gap-6"}>
          {sound}
          {voices}
          <If when={player.controller()}>
            <Buttons player={player} />
          </If>
          {platform.desktop && <Keys player={player} />}
        </View>
      </View>
    </Scroll>
  );
}
