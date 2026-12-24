import { cleanup, effect, type JSX, signal, Text, View } from "nsh";
import { type Player, stageRect, StageView, Story } from "kuroko-player-ui";

import { remember, settings } from "../settings";
import { openChecks } from "../shell/drawer";
import type { Studio } from "../studio";
import { storyFont } from "../theme";
import { Button, Empty, IconButton, RING } from "../ui";
import { t } from "../words";
import { Handles } from "./Handles";
import { stagePlace } from "./landing";
import type { Rehearsal } from "./rehearsal";
import { Scenery } from "./Scenery";
import { Writing } from "./Words";

/** What of a high pane is left below the stage, for its buttons and what is set there. */
const BELOW = 220;

/** The stage beside the page: the beat at the caret, as a player sees it, as large as its pane is wide. */
export function Stage(props: { rehearsal: Rehearsal }): JSX.Element {
  const { rehearsal } = props;
  const room = signal({ width: 0, height: 0 });
  // Sound is for who looks at it.
  effect(() => {
    const [on, heard] = [rehearsal.inView(), settings().sound && !rehearsal.hushed()];
    queueMicrotask(() => (on ? rehearsal.listen(heard) : rehearsal.rest()));
  });

  const started = () => (rehearsal.player()?.view() ?? null) !== null;
  /** The stage's shape in its room: a wide pane is not high enough for all of its width. */
  const height = () => {
    const { width, height } = rehearsal.player()?.game().stage ?? { width: 16, height: 9 };
    return Math.min((room().width * height) / width, Math.max(room().height - BELOW, 160));
  };
  return (
    <>
      <View
        class="absolute inset-x-4 inset-y-0"
        style={{ pointerEvents: "none" }}
        onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
      />
      <View class="px-4 pt-4">
        <View style={{ height: height() }}>
          <If when={rehearsal.player()} else={<Dark studio={rehearsal.studio} />}>
            {(player) => <Scene rehearsal={rehearsal} player={player()} />}
          </If>
        </View>
      </View>
      <View role="toolbar" accessibilityLabel={t("Rehearsal")} class="h-14 flex-row items-center px-4">
        <View class="min-w-0 flex-1 flex-row items-center">
          <Oddity rehearsal={rehearsal} />
        </View>
        <View class="flex-row items-center gap-1.5">
          <IconButton icon="restart" label={t("From the beginning")} placement="top" onPress={() => rehearsal.restart()} />
          <IconButton
            icon="previous"
            label={t("Back one line")}
            placement="top"
            disabled={(rehearsal.player()?.view()?.rollback ?? 0) < 1}
            onPress={() => rehearsal.back()}
          />
          <IconButton
            icon={rehearsal.playing() ? "stop" : "play"}
            label={rehearsal.playing() ? t("Stop") : t("Play from here")}
            placement="top"
            onPress={() => rehearsal.play()}
          />
          <IconButton
            icon="next"
            label={t("On to the next line")}
            placement="top"
            disabled={!started() || rehearsal.ended()}
            onPress={() => rehearsal.step()}
          />
        </View>
        <View class="flex-1 flex-row items-center justify-end gap-1">
          <IconButton
            icon={settings().sound ? "sound" : "mute"}
            label={settings().sound ? t("Mute") : t("Let it be heard")}
            placement="top"
            onPress={() => remember({ sound: !settings().sound })}
          />
          <IconButton
            icon="frame"
            label={t("Safe area")}
            placement="top"
            pressed={settings().safeArea}
            onPress={() => remember({ safeArea: !settings().safeArea })}
          />
        </View>
      </View>
    </>
  );
}

/** Says that no player sees this line as it is here. */
function Oddity(props: { rehearsal: Rehearsal }): JSX.Element {
  const { rehearsal } = props;
  return (
    <>
      <If when={rehearsal.oddity() === "by hand"}>
        <Button
          variant="ghost"
          size="sm"
          icon="variable"
          class="-ml-2"
          hint={t("Values were set by hand. Press to have what the story gives")}
          onPress={() => rehearsal.unset()}
        >
          {t("By hand")}
        </Button>
      </If>
      <If when={rehearsal.oddity() === "forced"}>
        <Text class="shrink truncate text-note text-faint">{t("No way leads here")}</Text>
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
  /** What is there can be changed: while the story plays, a press is one in the game. */
  const still = () => !rehearsal.playing() && !rehearsal.ended();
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
          accessibilityHint={t("Space goes on, Page Up goes back. What is on it can be changed")}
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
          <StageView player={player} state={rehearsal.draft()} width={picture().width} height={picture().height} />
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
