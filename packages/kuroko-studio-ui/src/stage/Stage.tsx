import { cleanup, effect, type JSX, signal, View } from "nsh";
import { type Player, stageRect, Story } from "kuroko-player-ui";

import { remember, settings } from "../settings";
import type { Studio } from "../studio";
import { storyFont } from "../theme";
import { Empty, IconButton, RING } from "../ui";
import { Handles } from "./Handles";
import type { Rehearsal } from "./rehearsal";

/** The stage beside the script: the beat at the caret, as a player sees it. */
export function Stage(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const seen = () => studio.workspace() === "script";
  // Sound is for who looks at it.
  effect(() => {
    const [on, heard] = [seen(), settings().sound && !rehearsal.hushed()];
    queueMicrotask(() => (on ? rehearsal.listen(heard) : rehearsal.rest()));
  });
  const playing = () => rehearsal.player()?.auto() ?? false;
  const started = () => (rehearsal.player()?.view() ?? null) !== null;
  return (
    <View class="flex-1">
      <If
        when={rehearsal.player()}
        else={<Empty icon="play" title="Nothing to rehearse yet" hint="The stage comes up once the game can be read. The problems below the script say what is in the way." />}
      >
        {(player) => <Scene rehearsal={rehearsal} player={player()} />}
      </If>
      <View role="toolbar" accessibilityLabel="Rehearsal" class="h-10 flex-row items-center gap-0.5 border-t border-border px-2">
        <IconButton icon="restart" label="From the beginning" placement="top" onPress={() => rehearsal.restart()} />
        <IconButton
          icon="previous"
          label="Back one line"
          placement="top"
          disabled={(rehearsal.player()?.view()?.rollback ?? 0) < 1}
          onPress={() => rehearsal.back()}
        />
        <IconButton
          icon={playing() ? "stop" : "play"}
          label={playing() ? "Stop" : "Play from here"}
          placement="top"
          onPress={() => rehearsal.play()}
        />
        <IconButton
          icon="next"
          label="On to the next line"
          placement="top"
          disabled={!started() || rehearsal.ended()}
          onPress={() => rehearsal.step()}
        />
        <View class="flex-1" />
        <IconButton
          icon={settings().sound ? "sound" : "mute"}
          label={settings().sound ? "Mute" : "Let it be heard"}
          placement="top"
          onPress={() => remember({ sound: !settings().sound })}
        />
        <IconButton
          icon="frame"
          label="Safe area"
          placement="top"
          pressed={settings().safeArea}
          onPress={() => remember({ safeArea: !settings().safeArea })}
        />
      </View>
    </View>
  );
}

/** The beat on the stage in whatever room there is, to look at only. */
export function Preview(props: { rehearsal: Rehearsal }): JSX.Element {
  return (
    <View class="flex-1 bg-background p-6">
      <If
        when={props.rehearsal.player()}
        else={<Empty icon="play" title="Nothing to show yet" hint="The stage comes up once the game can be read." />}
      >
        {(player) => <Scene rehearsal={props.rehearsal} player={player()} still />}
      </If>
    </View>
  );
}

function Scene(props: { rehearsal: Rehearsal; player: Player; still?: boolean }): JSX.Element {
  const { rehearsal, player } = props;
  const room = signal({ width: 0, height: 0 });
  /** What of the room the picture fills: all of it where it may bleed, else the stage's shape. */
  const picture = () => {
    const { width, height, fit_mode } = player.game().stage;
    if (fit_mode === "cover_safe") return { x: 0, y: 0, ...room() };
    const rect = stageRect(room().width, room().height, width / height);
    // Beside the script it stands on its buttons.
    return props.still ? rect : { ...rect, y: 0 };
  };
  const stage = () => rehearsal.draft() ?? player.stage();
  if (!props.still) cleanup(() => (rehearsal.view = null));
  return (
    <View
      class="flex-1 overflow-hidden bg-background"
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0}>
        <View
          ref={(view) => {
            if (!props.still) rehearsal.view = view;
          }}
          focusable
          role="group"
          testID="stage"
          accessibilityLabel="Stage"
          accessibilityHint="Press it, or Space, to go on"
          class={`absolute overflow-hidden bg-stage ${storyFont(player.game().theme)} ${RING}`}
          style={{
            left: picture().x,
            top: picture().y,
            width: picture().width,
            height: picture().height,
          }}
          onPress={() => rehearsal.step()}
          onKeyDown={({ key }) => {
            if (key === " " || key === "Enter") rehearsal.step();
            if (key === "PageUp") rehearsal.back();
          }}
        >
          <Story
            rehearsal
            player={player}
            width={picture().width}
            height={picture().height}
            stage={rehearsal.draft()}
            overStage={
              <If when={props.still ? null : stage()}>
                {(now) => (
                  <Handles
                    rehearsal={rehearsal}
                    snapshot={now().snapshot}
                    url={player.url}
                    width={picture().width}
                    height={picture().height}
                  />
                )}
              </If>
            }
          />
          <If when={settings().safeArea && !props.still}>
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
