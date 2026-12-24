import { cleanup, computed, effect, type JSX, keymap, lifecycle, platform, signal, untracked, View, type ViewRef, type WheelEvent } from "nsh";

import { follow } from "./follow";
import { type KeyAction, type KeyEntry, keyOf, keysOf } from "./keys";
import { Menu } from "./menu/Menu";
import { TitleScreen } from "./menu/Title";
import { type Player, type Question as Asked, QUICK_SLOT } from "./player";
import { StageView } from "./stage/StageView";
import { EntryCard } from "./story/EntryCard";
import { Story } from "./story/Story";
import { Confirm, InterfaceFrame, SoundContext, Toaster } from "./ui";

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
        onKeyDown={({ key, repeat }) => key === "Control" && !repeat && !covered() && player.startSkip(true)}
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

/** What each key does. */
const DOES: Readonly<Record<KeyAction, (player: Player) => void>> = {
  advance: (player) => player.press(),
  back: (player) => player.rollback(1),
  previousChoice: (player) => void player.previousChoice(),
  nextChoice: (player) => player.nextChoice(),
  skip: (player) => player.toggleSkip(),
  auto: (player) => player.toggleAuto(),
  hide: (player) => player.toggleHidden(),
  save: (player) => player.openPage("save"),
  load: (player) => player.openPage("load"),
  quickSave: (player) => void player.save(QUICK_SLOT),
  quickLoad: (player) => {
    if (player.saves().has(QUICK_SLOT)) player.askLoad(QUICK_SLOT);
  },
  backlog: (player) => player.openPage("backlog"),
  glossary: (player) => player.openGlossary(),
  settings: (player) => player.openPage("settings"),
};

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
  const entries = (anywhere: boolean) => {
    const { keys } = player.preferences();
    const wanted = keysOf(player.game()).filter((entry) => (entry.anywhere ?? false) === anywhere);
    return [...wanted.filter(({ action }) => !(action in keys)), ...wanted.filter(({ action }) => action in keys)];
  };
  effect(() => {
    if (!reads()) return;
    entries(false).forEach(bind);
  });
  effect(() => {
    if (!inStory()) return;
    entries(true).forEach(bind);
    cleanup(keymap.bind("escape", () => (player.hidden() ? player.toggleHidden() : player.openPage("save")), options));
  });
  effect(() => {
    if (reads()) cleanup(keymap.bind("enter", () => player.press(), { ...options, overFocused: "pointer" }));
  });
}
