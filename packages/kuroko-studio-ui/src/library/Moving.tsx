// What moves, in the large preview: a video, and what is shown on a copy of the stage.

import { batch, cleanup, computed, effect, type JSX, signal, Text, untracked, Video, type VideoRef, View } from "nsh";
import { follow, type StageState, StageView } from "kuroko-player-ui";

import { demonstration, movable, moment } from "../stage/demo";

import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Button, IconButton, Select } from "../ui";
import { t } from "../words";
import type { Item } from "./items";
import { Time } from "./Transport";

/** How long the stage is as it was before a demonstration begins, and how often it looks whether its pictures are there. */
const BEFORE_MS = 350;
/** After how long without another one a place in a paused video is the one that is meant. */
const SETTLED_MS = 160;
/** How long it may take to its picture there. */
const DRAWN_MS = 1500;
/** How long before its end a video shows its last picture for certain, in seconds. */
const LAST = 0.1;
/** How often a video says where it is, in milliseconds. */
const TICK = 100;
/** And how often while it runs only to its next picture. */
const SOON = 20;

export interface FilmProps {
  studio: Studio;
  src: string;
  label: string;
  onFailed: (message: string) => void;
}

/** A video: its first picture, until it is played. It is decoded only while it is here. */
export function Film(props: FilmProps): JSX.Element {
  const playing = signal(false);
  const [position, whole] = [signal(0), signal(0)];
  const muted = signal(false);
  const ended = signal(false);
  let video: VideoRef | undefined;
  // On Windows a paused video keeps the picture it had when it is sent elsewhere: it runs, silently, to the next one.
  const drawing = signal(false);
  let settling: number | undefined;
  const rest = () => {
    clearTimeout(settling);
    drawing.set(false);
  };
  const seek = (to: number) => {
    rest();
    ended.set(false);
    position.set(to);
    // The last picture is a little before the end.
    video?.seek(Math.min(to, Math.max(0, untracked(whole) - LAST)));
    if (untracked(playing)) return;
    settling = setTimeout(() => {
      drawing.set(true);
      settling = setTimeout(rest, DRAWN_MS);
    }, SETTLED_MS);
  };
  cleanup(rest);
  // Two at once are too many.
  props.studio.listener.stop();
  return (
    <View class="flex-1">
      <View class="flex-1 bg-stage">
        <Video
          ref={(view: VideoRef) => {
            video = view;
          }}
          testID="film"
          accessibilityLabel={props.label}
          src={props.src}
          paused={!playing() && !drawing()}
          muted={muted() || !playing()}
          volume={props.studio.listener.volume()}
          progressUpdateInterval={drawing() ? SOON : TICK}
          class="absolute inset-0"
          style={{ objectFit: "contain" }}
          onLoad={({ duration }) => whole.set(duration)}
          onProgress={({ currentTime, duration }) => {
            if (!untracked(playing)) return rest();
            position.set(currentTime);
            if (duration > 0) whole.set(duration);
          }}
          onEnd={() => {
            if (!untracked(playing)) return rest();
            batch(() => {
              playing.set(false);
              ended.set(true);
              position.set(whole());
            });
          }}
          onError={({ message }) => props.onFailed(message)}
        />
      </View>
      <View class="h-12 flex-row items-center gap-1 border-t border-border px-3">
        <IconButton
          size="sm"
          icon={playing() ? "pause" : "play"}
          label={playing() ? t("Pause") : t("Play")}
          placement="top"
          disabled={whole() === 0}
          onPress={() => {
            if (ended() || position() >= whole() - LAST) seek(0);
            rest();
            playing.update((on) => !on);
          }}
        />
        <IconButton
          size="sm"
          icon="stop"
          label={t("Stop, back to the start")}
          placement="top"
          disabled={!playing() && position() === 0}
          onPress={() => {
            playing.set(false);
            seek(0);
          }}
        />
        <Time class="flex-1" position={position()} whole={whole()} onSeek={seek} />
        <IconButton size="sm" icon={muted() ? "mute" : "sound"} label={muted() ? t("Hear it again") : t("Mute it")} placement="top" onPress={() => muted.update((on) => !on)} />
      </View>
    </View>
  );
}

/** What of the library needs a stage to be seen at all. */
export const PLAYED: readonly Item["kind"][] = ["mask", "transition", "effect", "particle", "animation"];

export interface StagedProps {
  studio: Studio;
  rehearsal: Rehearsal;
  item: Item;
  label: string;
  /** What stands beside the buttons. */
  children?: JSX.Element;
}

/** Something on a copy of what is on the stage. A transition, an effect or a movement is played, and played again. */
export function Staged(props: StagedProps): JSX.Element {
  const { studio, rehearsal } = props;
  const { item } = untracked(() => props);
  const room = signal({ width: 0, height: 0 });
  const led = signal<StageState | null>(null);
  const turn = signal(0);
  const plays = PLAYED.includes(item.kind);
  const scene = untracked(() => rehearsal.scene());
  const keyframes = item.kind === "animation" ? studio.snapshot().animations[item.key] : undefined;
  const who = signal(movable(scene)[0]!.id);
  const [time, playing] = [signal(0), signal(false)];

  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** Shows it from the start. */
  const play = () => {
    clearTimeout(waiting);
    if (keyframes !== undefined) {
      time.set(0);
      return playing.set(true);
    }
    const { first, then } = demonstration(studio, item, scene, untracked(turn));
    turn.update((count) => count + 1);
    led.set(first);
    waiting = setTimeout(() => led.set(then), plays ? BEFORE_MS : 0);
  };
  const moved = computed(() => (keyframes === undefined ? null : moment(studio, keyframes, scene, who(), time())));
  const state = () => moved() ?? led();
  if (keyframes !== undefined) {
    effect(() => {
      if (!playing()) return;
      const start = performance.now() - untracked(time);
      let frame = requestAnimationFrame(function step() {
        const age = performance.now() - start;
        // What repeats is shown twice: then its seam was seen.
        const end = keyframes.duration_ms * (keyframes.loop ? 2 : 1);
        if (age >= end) {
          batch(() => {
            time.set(keyframes.duration_ms);
            playing.set(false);
          });
          return;
        }
        time.set(Math.round(age % keyframes.duration_ms));
        frame = requestAnimationFrame(step);
      });
      cleanup(() => cancelAnimationFrame(frame));
    });
  }
  // The stage is measured first: what plays is seen from its start.
  follow(
    () => room().width > 0,
    (there) => there && play(),
  );
  cleanup(() => clearTimeout(waiting));
  return (
    <View class="flex-1">
      <View
        role="image"
        accessibilityLabel={props.label}
        class="flex-1 overflow-hidden bg-stage"
        onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
      >
        <If
          when={rehearsal.player()}
          else={
            <View class="flex-1 items-center justify-center p-8">
              <Text class="text-center text-body text-stage-foreground/70">{t("The game cannot be shown before its problems are solved.")}</Text>
            </View>
          }
        >
          {(player) => (
            <If when={room().width > 0 && state() !== null}>
              <StageView player={player()} state={state()} width={room().width} height={room().height} />
            </If>
          )}
        </If>
      </View>
      <View class="h-12 flex-row items-center gap-1 border-t border-border px-3">
        <If when={plays && keyframes === undefined}>
          <Button size="sm" icon="restart" onPress={play}>{t("Show it again")}</Button>
        </If>
        <If when={keyframes}>
          {(frames) => (
            <>
              <IconButton
                size="sm"
                icon={playing() ? "pause" : "play"}
                label={playing() ? t("Pause") : t("Play")}
                placement="top"
                onPress={() => {
                  if (!playing() && time() >= frames().duration_ms) time.set(0);
                  playing.update((on) => !on);
                }}
              />
              <Time
                class="min-w-40 flex-1"
                position={time() / 1000}
                whole={frames().duration_ms / 1000}
                onSeek={(to) => {
                  playing.set(false);
                  time.set(Math.round(to * 1000));
                }}
              />
              <Text class="text-note text-muted-foreground">{t("shown on")}</Text>
              <Select
                label={t("What it moves here")}
                variant="plain"
                value={who()}
                options={movable(scene).map(({ id, name }) => ({ value: id, title: name ?? t("The camera") }))}
                onChange={(value) => {
                  if (value !== null) who.set(value);
                  play();
                }}
              />
            </>
          )}
        </If>
        {props.children}
      </View>
    </View>
  );
}
