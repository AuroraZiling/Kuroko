import { cleanup, computed, effect, type JSX, keymap, lifecycle, platform, signal, untracked, View, type ViewRef, type WheelEvent } from "nsh";

import { follow } from "./follow";
import { Menu } from "./menu/Menu";
import { Title, TitleBackdrop } from "./menu/Title";
import { type Player, type Question as Asked, QUICK_SLOT } from "./player";
import { StageView } from "./stage/StageView";
import { Story } from "./story/Story";
import { Confirm, InterfaceFrame, Toaster } from "./ui";

export interface PlayerViewProps {
  player: Player;
  /** The player has its window to itself: settings offer full screen. */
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
  const covered = () => player.page() !== null || player.question() !== null;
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
    if (state === "background") void player.flush();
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

  return (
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
      onKeyDown={({ key, repeat }) => key === "Control" && !repeat && !covered() && player.startSkip()}
      onKeyUp={({ key }) => key === "Control" && player.stopSkip()}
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
          else={
            <>
              <TitleBackdrop player={player} />
              <InterfaceFrame rect={{ x: 0, y: 0, ...size() }}>
                <Title player={player} />
              </InterfaceFrame>
            </>
          }
        >
          <Story player={player} width={size().width} height={size().height} />
        </If>
        <InterfaceFrame open rect={{ x: 0, y: 0, ...size() }}>
          <If when={player.page() === null}>
            <Toaster message={player.notice()} />
          </If>
          <Menu player={player} size={size()} ownWindow={props.ownWindow ?? false} bar={props.bar} />
          <Question player={player} />
        </InterfaceFrame>
      </If>
    </View>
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
      onConfirm={() => player.answer(true)}
      onClose={() => player.answer(false)}
    />
  );
}

/**
 * The story's keys. They are bound only while the story has the window: a page keeps its Escape, and a screen of the
 * game's own keeps every key but the ones that lead to the menu.
 */
function bindKeys(player: Player): void {
  const inStory = computed(() => player.screen() === "story" && player.page() === null && player.question() === null);
  const reads = computed(() => inStory() && player.view()?.beat.type !== "call");
  const options = { scope: "window", when: "notEditing" } as const;
  effect(() => {
    if (!inStory()) return;
    const unbind = keymap.bind(
      {
        f5: () => void player.save(QUICK_SLOT),
        f9: () => player.saves().has(QUICK_SLOT) && player.askLoad(QUICK_SLOT),
        escape: () => (player.hidden() ? player.toggleHidden() : player.openPage("save")),
      },
      options,
    );
    cleanup(unbind);
  });
  effect(() => {
    if (!reads()) return;
    const press = () => player.press();
    const unbind = [
      keymap.bind({ space: press, enter: press }, { ...options, overFocused: "pointer" }),
      keymap.bind("pageup", () => player.rollback(1), { ...options, repeat: true }),
      keymap.bind(
        {
          a: () => player.toggleAuto(),
          h: () => player.toggleHidden(),
          s: () => player.openPage("save"),
          l: () => player.openPage("load"),
          b: () => player.openPage("backlog"),
        },
        options,
      ),
    ];
    cleanup(() => unbind.forEach((remove) => remove()));
  });
}
