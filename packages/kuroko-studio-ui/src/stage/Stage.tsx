import { cleanup, computed, effect, type JSX, signal, Text, View } from "nsh";
import { type Player, stageRect, type StageSnapshot, type StageState, StageView, Story } from "kuroko-player-ui";

import { remember, settings } from "../settings";
import { openChecks } from "../shell/diagnosis";
import type { Studio } from "../studio";
import { storyFont } from "../theme";
import { Button, Empty, IconButton, RING, Tooltip } from "../ui";
import { t, w } from "../words";
import { Handles } from "./Handles";
import { stagePlace } from "./landing";
import type { Rehearsal } from "./rehearsal";
import { Scenery } from "./Scenery";
import { Writing } from "./Words";

/** How high its buttons are, with the edge above the stage. */
const BUTTONS = 60;

export interface StageProps {
  rehearsal: Rehearsal;
  /** What of a high pane is left below it, in points, for the form there. Without one it takes all the room there is. */
  below?: number;
  /** How high its pane is. */
  high: number;
  /** The way to the script stands somewhere else for this line. */
  led?: boolean;
}

/** The stage: the beat at the caret, as a player sees it, as large as its pane is wide. */
export function Stage(props: StageProps): JSX.Element {
  const { rehearsal } = props;
  const { full } = rehearsal;
  const wide = signal(0);
  // Sound is for who looks at it.
  effect(() => {
    const [on, heard] = [rehearsal.inView(), settings().sound && !rehearsal.hushed()];
    queueMicrotask(() => (on ? rehearsal.listen(heard) : rehearsal.rest()));
  });

  const started = () => (rehearsal.player()?.view() ?? null) !== null;
  /** The stage's shape in its room: a wide pane is not high enough for all of its width. */
  const height = () => {
    const { width, height } = rehearsal.player()?.game().stage ?? { width: 16, height: 9 };
    const below = BUTTONS + (props.below ?? 0);
    return Math.min((wide() * height) / width, Math.max(props.high - below, 160));
  };
  return (
    <>
      <View class="px-4 pt-4">
        <View style={{ height: height() }} onLayout={({ bounds }) => wide.set(bounds.size.width)}>
          <If when={rehearsal.player()} else={<Dark studio={rehearsal.studio} />}>
            {(player) => <Scene rehearsal={rehearsal} player={player()} />}
          </If>
        </View>
      </View>
      <View role="toolbar" accessibilityLabel={t("Rehearsal")} class="@container h-11 flex-row items-center gap-0.5 px-3">
        <IconButton size="sm" icon="restart" label={t("From the beginning")} placement="top" onPress={() => rehearsal.restart()} />
        <IconButton
          size="sm"
          icon="previous"
          label={t("Back one line")}
          placement="top"
          disabled={(rehearsal.player()?.view()?.rollback ?? 0) < 1}
          onPress={() => rehearsal.back()}
        />
        <IconButton
          size="sm"
          icon={rehearsal.playing() ? "stop" : "play"}
          label={rehearsal.playing() ? t("Stop") : t("Play from here")}
          placement="top"
          onPress={() => rehearsal.play()}
        />
        <IconButton
          size="sm"
          icon="next"
          label={t("On to the next line")}
          placement="top"
          disabled={!started() || rehearsal.ended()}
          onPress={() => rehearsal.step()}
        />
        <View class="min-w-0 flex-1 flex-row items-center gap-3 pl-2">
          <If when={rehearsal.beat()}>
            {(beat) => (
              <Text
                accessibilityLabel={t("Beat %{number} of %{of} in this part", { number: beat().number, of: beat().of })}
                class="text-note text-muted-foreground tabular-nums"
              >
                {`${beat().number} / ${beat().of}`}
              </Text>
            )}
          </If>
          <If when={rehearsal.playing()} else={<Oddity rehearsal={rehearsal} />}>
            <Text class="min-w-0 shrink truncate text-note text-muted-foreground">{t("Goes on by itself")}</Text>
          </If>
        </View>
        <If when={!rehearsal.retouched() && !props.led && rehearsal.beat() !== null}>
          <Handoff onPress={() => rehearsal.open()} />
        </If>
        <IconButton
          size="sm"
          icon={settings().sound ? "sound" : "mute"}
          label={settings().sound ? t("Mute") : t("Let it be heard")}
          placement="top"
          onPress={() => remember({ sound: !settings().sound })}
        />
        <IconButton
          size="sm"
          icon="frame"
          label={t("Safe area")}
          placement="top"
          pressed={settings().safeArea}
          onPress={() => remember({ safeArea: !settings().safeArea })}
        />
        <IconButton
          size="sm"
          icon={full() ? "shrink" : "expand"}
          label={full() ? t("Leave the full screen") : t("Full screen")}
          placement="top"
          align="end"
          onPress={() => full.update((on) => !on)}
        />
      </View>
    </>
  );
}

/** The way to where this line is changed, from beside anything but the script. A narrow stage has only its sign. */
function Handoff(props: { onPress: () => void }): JSX.Element {
  return (
    <>
      <View class="hidden @min-[460px]:flex">
        <Button size="sm" variant="ghost" icon="scene" hint={t("Opens the script at this line")} onPress={props.onPress}>
          {t("Edit in Write")}
        </Button>
      </View>
      <View class="@min-[460px]:hidden">
        <IconButton size="sm" icon="scene" label={t("Edit in Write")} placement="top" onPress={props.onPress} />
      </View>
    </>
  );
}

/** Stands behind everyone where the script has no picture yet, and by itself where it has no line: a stage is never black. */
function lit(state: StageState | null, player: Player): StageState | null {
  if (state !== null && (state.snapshot.backdrop !== null || state.snapshot.video !== null)) return state;
  const { width, height, fit_mode } = player.game().stage;
  const empty: StageSnapshot = {
    width, height, fit_mode, backdrop: null, video: null, characters: [], camera: { zoom: 1, x: 0, y: 0 }, effects: [],
  };
  const description = state === null ? t("The first line of the scene lights the stage") : t("No picture is behind this line yet");
  const backdrop = { kind: "bg" as const, key: t("still open"), description, path: null };
  const { snapshot, cues, instant } = state ?? { snapshot: empty, cues: [], instant: true };
  return { snapshot: { ...snapshot, backdrop }, cues, instant };
}

/** Why the way to a line was forced, as far as that is known. */
const FORCED: { readonly [oddity: string]: string | undefined } = {
  barred: w("Forced preview: its conditions are not met"),
  "cut off": w("Forced preview: nothing leads here"),
  forced: w("Forced preview"),
};

/** Says that no player sees this line as it is here. */
export function Oddity(props: { rehearsal: Rehearsal }): JSX.Element {
  const { rehearsal } = props;
  return (
    <>
      <If when={rehearsal.oddity() === "by hand"}>
        <Button
          variant="ghost"
          size="sm"
          icon="variable"
          class="-mx-2"
          hint={t("Values were set by hand. Press to have what the story gives")}
          onPress={() => rehearsal.unset()}
        >
          {t("By hand")}
        </Button>
      </If>
      <If when={FORCED[rehearsal.oddity() ?? ""]}>
        {(why) => (
          <View tooltip={<Tooltip label={t(why())} placement="top" />} accessibilityLabel={t(why())} class="@container min-w-0 flex-1">
            <Text class="hidden truncate text-note text-faint @min-[255px]:flex">{t(why())}</Text>
            <Text class="truncate text-note text-faint @min-[255px]:hidden">{t("Forced||a preview")}</Text>
          </View>
        )}
      </If>
    </>
  );
}

/** What stands in for the stage while the files are no game. */
export function Dark(props: { studio: Studio }): JSX.Element {
  return (
    <View class="flex-1 rounded-(--radius-card) bg-muted">
      <Empty icon="play" title={t("The stage is dark")} hint={t("It lights up once the game can be read.")}>
        <Button icon="warning" onPress={() => openChecks(props.studio, "problems")}>{t("See what is in the way")}</Button>
      </Empty>
    </View>
  );
}

function Scene(props: { rehearsal: Rehearsal; player: Player }): JSX.Element {
  const { rehearsal, player } = props;
  const room = signal({ width: 0, height: 0 });
  /** What of the room the picture fills: all of it where it may bleed, else the stage's shape. */
  const picture = () => {
    const { width, height, fit_mode } = player.game().stage;
    return fit_mode === "cover_safe" ? { x: 0, y: 0, ...room() } : stageRect(room().width, room().height, width / height);
  };
  const stage = () => rehearsal.draft() ?? player.stage();
  const shown = computed(() => lit(stage(), player));
  /**
   * What is there can be changed, beside the script: while the story plays, and beside anything else, a press is one in
   * the game.
   */
  const still = () => rehearsal.retouched() && !rehearsal.playing() && !rehearsal.ended();
  const font = () => storyFont(player.game().theme);
  const writing = new Writing(rehearsal, player, font);
  // What is on it hears its own keys.
  let focused = false;
  cleanup(() => (rehearsal.view = null));
  cleanup(rehearsal.studio.hand.place(stagePlace(rehearsal)));
  return (
    <View
      class="flex-1"
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0}>
        <View
          ref={(view) => {
            rehearsal.view = view;
          }}
          focusable
          role="group"
          testID="stage"
          accessibilityLabel={t("Stage")}
          accessibilityHint={
            rehearsal.retouched() ? t("Space goes on, Page Up goes back. What is on it can be changed") : t("Space goes on, Page Up goes back")
          }
          class={`absolute overflow-hidden rounded-(--radius-card) bg-stage ${font()} ${RING}`}
          style={{
            left: picture().x,
            top: picture().y,
            width: picture().width,
            height: picture().height,
          }}
          onPress={() => rehearsal.step()}
          onFocus={() => {
            focused = true;
          }}
          onBlur={() => {
            focused = false;
          }}
          onKeyDown={({ key }) => {
            if (key === "PageDown" || (focused && (key === " " || key === "Enter"))) rehearsal.step();
            if (key === "PageUp") rehearsal.back();
          }}
        >
          <StageView player={player} state={shown()} width={picture().width} height={picture().height} />
          <If when={still() ? stage() : null}>
            {(now) => (
              <>
                <Scenery rehearsal={rehearsal} snapshot={now().snapshot} />
                <Handles
                  rehearsal={rehearsal}
                  snapshot={now().snapshot}
                  url={player.url}
                  file={player.file}
                  width={picture().width}
                  height={picture().height}
                />
              </>
            )}
          </If>
          <If when={rehearsal.targeted()}>
            <View testID="target" class="pointer-events-none absolute inset-0 rounded-(--radius-card) border-3 border-accent" />
          </If>
          <Story rehearsal retouch={writing} player={player} width={picture().width} height={picture().height} />
          <If when={settings().safeArea}>
            <SafeArea player={player} width={picture().width} height={picture().height} />
          </If>
        </View>
      </If>
    </View>
  );
}

/** What is seen on every screen: the stage's own shape where the picture bleeds over it, and nine tenths of it. */
function SafeArea(props: { player: Player; width: number; height: number }): JSX.Element {
  const shape = () => {
    const { width, height } = props.player.game().stage;
    return stageRect(props.width, props.height, width / height);
  };
  const inner = () => {
    const { x, y, width, height } = shape();
    return { left: x + width * 0.05, top: y + height * 0.05, width: width * 0.9, height: height * 0.9 };
  };
  return (
    <View class="pointer-events-none absolute inset-0" testID="safe-area">
      <View
        class="absolute border border-white/60"
        style={{ left: shape().x, top: shape().y, width: shape().width, height: shape().height }}
      />
      <View class="absolute border border-dashed border-white/60" style={inner()} />
    </View>
  );
}
