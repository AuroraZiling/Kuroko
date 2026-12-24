import { cleanup, computed, effect, inputModality, type JSX, keymap, lifecycle, platform, type Point, signal, untracked, View, type ViewRef, type WheelEvent } from "nsh";

import { DOES } from "./actions";
import { follow } from "./follow";
import { type KeyEntry, keyOf } from "./keys";
import { Menu } from "./menu/Menu";
import { TitleScreen } from "./menu/Title";
import { Pad, PadContext } from "./pad/pad";
import type { Player, Question as Asked } from "./player";
import { StageView } from "./stage/StageView";
import { EntryCard } from "./story/EntryCard";
import { Story } from "./story/Story";
import { Confirm, InterfaceFrame, ReachContext, SoundContext, Toaster } from "./ui";
import { narrate } from "./voicing/narrate";
import { VoicingContext } from "./voicing/voicing";

export interface PlayerViewProps {
  player: Player;
  /** The player has its window to itself: where there are windows, the settings offer its size and full screen. */
  ownWindow?: boolean;
  /** What the host keeps at the top of the window, over the player. The menu covers the window, so it shows it too. */
  bar?: () => JSX.Element;
}

/** How far a wheel turns before the story goes back one more beat, in lines and in points. */
const NOTCH = { lines: 1, points: 60 } as const;
/** A pause after which the wheel starts anew. */
const WHEEL_REST_MS = 250;
/** How far the mouse is moved when it is not only the table. */
const NUDGE = 3;
/** How far a finger swipes. */
const SWIPE = 48;

/** A whole player: the stage, the dialogue, the menus, and what a player's hands do. */
export function PlayerView(props: PlayerViewProps) {
  const { player } = props;
  let root!: ViewRef;
  const size = signal({ width: 0, height: 0 });
  const inStory = () => player.screen() === "story";
  const covered = () => player.covered();
  const beat = () => player.view()?.beat;

  bindKeys(player);
  narrate(player);
  const pad = new Pad(player);
  // Another window's controller is none of the story's.
  const heard = player.pads?.listen((event) => (event.type === "lost" || lifecycle() === "active") && pad.hear(event));
  if (heard) cleanup(heard);
  let pointer: Point | null = null;
  const pointed = (to: Point) => {
    // A mouse that lies still hears of what moves under it, too.
    pointer ??= to;
    if (Math.hypot(to.x - pointer.x, to.y - pointer.y) <= NUDGE) return;
    pointer = to;
    pad.reach.use(false);
  };
  // Who takes the mouse or the keyboard sees their focus again, and not the controller's.
  follow(inputModality, () => pad.reach.use(false));

  // A control that leaves takes the keyboard's focus with it: the story takes it back.
  let had: unknown;
  effect(() => {
    const kind = beat()?.type;
    const next = `${inStory()} ${covered()} ${kind === "choice" || kind === "call"}`;
    if (next === had) return;
    had = next;
    if (!untracked(covered)) queueMicrotask(() => root.focus());
  });
  // The key's release goes to the window that has the focus then.
  follow(lifecycle, (state) => {
    if (state !== "active") player.stopSkip();
    player.setAway(state !== "active");
    if (state === "background") void player.leave();
  });

  let turned = 0;
  let turnedAt = 0;
  const wheel = ({ delta, deltaMode, modifiers }: WheelEvent) => {
    if (modifiers.control || covered() || !inStory()) return;
    const now = performance.now();
    if (now - turnedAt > WHEEL_REST_MS || delta.y > 0) turned = 0;
    turnedAt = now;
    if (delta.y > 0) return;
    turned -= delta.y;
    const steps = Math.floor(turned / NOTCH[deltaMode === "lines" ? "lines" : "points"]);
    if (steps < 1) return;
    turned = 0;
    player.rollback(1);
  };

  const silent = Object.keys(player.game().theme.sounds).length === 0;
  return (
    <VoicingContext.Provider value={player.voicing}>
      <PadContext.Provider value={pad}>
        <ReachContext.Provider value={pad.reach}>
          <SoundContext.Provider value={silent ? null : (of) => player.sound(of)}>
            <View
              ref={root}
              testID="player"
              class="flex-1 overflow-hidden bg-stage outline-none"
              focusable
              role="group"
              accessibilityLabel={player.game().title}
              onLayout={({ bounds }) => size.set({ width: bounds.size.width, height: bounds.size.height })}
              onPress={() => player.press()}
              onLongPress={() => !platform.desktop && player.toggleHidden()}
              onContextMenu={() => platform.desktop && player.toggleHidden()}
              onWheel={wheel}
              onMouseMove={({ pagePosition }) => pointed(pagePosition)}
              onKeyDown={({ key, repeat }) => {
                pad.reach.use(false);
                if (key === "Control" && !repeat && !covered()) player.startSkip(true);
              }}
              onKeyUp={({ key }) => key === "Control" && player.releaseSkip()}
              panActivation={{ activeOffsetX: 24, activeOffsetY: -24 }}
              onPanEnd={({ translation: { x, y }, cancelled }) => {
                if (cancelled || covered() || !inStory() || platform.desktop) return;
                if (x > SWIPE && x > Math.abs(y)) player.rollback(1);
                else if (-y > SWIPE && -y > Math.abs(x)) player.openPage("backlog");
              }}
            >
              <If when={size().width > 0}>
                <StageView player={player} width={size().width} height={size().height} paused={covered()} />
                <If
                  when={inStory()}
                  else={<TitleScreen player={player} size={size()} />}
                >
                  <Story player={player} width={size().width} height={size().height} />
                </If>
                <InterfaceFrame open rect={{ x: 0, y: 0, ...size() }}>
                  <If when={player.page() === null}>
                    <Toaster message={player.notice()} />
                  </If>
                  <Menu player={player} size={size()} ownWindow={props.ownWindow ?? false} bar={props.bar} />
                  <EntryCard player={player} />
                  <Question player={player} />
                </InterfaceFrame>
              </If>
            </View>
          </SoundContext.Provider>
        </ReachContext.Provider>
      </PadContext.Provider>
    </VoicingContext.Provider>
  );
}

function Question(props: { player: Player }) {
  const { player } = props;
  // The words stay while the dialog goes away.
  let last: Asked = { title: "", message: "", action: "", run() {} };
  const question = () => (last = player.question() ?? last);
  return (
    <Confirm
      open={player.question() !== null}
      title={question().title}
      message={question().message}
      action={question().action}
      danger={question().danger}
      field={question().field}
      onConfirm={(text) => player.answer(true, text)}
      onClose={() => player.answer(false)}
    />
  );
}

/**
 * The story's keys: Enter and Escape, which nobody can change, and the ones of `KEYS` where the player has them. They
 * are bound only while the story has the window: a page keeps its Escape, and a screen of the game's own keeps every
 * key but the ones that work anywhere.
 */
function bindKeys(player: Player): void {
  const inStory = computed(() => player.screen() === "story" && !player.covered());
  const reads = computed(() => inStory() && player.view()?.beat.type !== "call");
  const options = { when: "notEditing" } as const;
  const bind = (entry: KeyEntry) => {
    const key = keyOf(player.preferences(), entry);
    if (key === "") return;
    const more = { ...options, repeat: entry.repeat ?? false, overFocused: entry.action === "advance" ? ("pointer" as const) : false };
    const run = () => DOES[entry.action](player);
    try {
      cleanup(keymap.bind(key, run, more));
    } catch (error) {
      // Kept on another system, or by hand.
      console.warn(`the key ${key} is none here:`, error);
      cleanup(keymap.bind(entry.key, run, more));
    }
  };
  // Of two actions with one key the newest binding runs: the player's own choice comes after what they did not touch.
  const entries = (where: "story" | "anywhere" | "always") => {
    const { keys } = player.preferences();
    const wanted = player.keys().filter((entry) => (entry.always ? "always" : entry.anywhere ? "anywhere" : "story") === where);
    return [...wanted.filter(({ action }) => !(action in keys)), ...wanted.filter(({ action }) => action in keys)];
  };
  effect(() => {
    if (!reads()) return;
    entries("story").forEach(bind);
  });
  effect(() => entries("always").forEach(bind));
  effect(() => {
    if (!inStory()) return;
    entries("anywhere").forEach(bind);
    cleanup(keymap.bind("escape", () => (player.hidden() ? player.toggleHidden() : player.openMenu()), options));
  });
  effect(() => {
    if (reads()) cleanup(keymap.bind("enter", () => player.press(), { ...options, overFocused: "pointer" }));
  });
}
