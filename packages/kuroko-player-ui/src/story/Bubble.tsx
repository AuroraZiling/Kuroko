import {
  type AnimatedNode,
  type AnimatedValue,
  Canvas,
  cleanup,
  type CanvasRenderingContext2D,
  computed,
  createAnimatedValue,
  createMotion,
  effect,
  Image,
  type JSX,
  reduceMotion,
  signal,
  Text,
  untracked,
  View,
} from "nsh";

import { OwnPart, partProps } from "../parts";
import type { Player } from "../player";
import type { Speaker, StageCue } from "../runtime/protocol";
import { shapeOf } from "../stage/models";
import { FIGURE_ASPECT } from "../stage/Placeholder";
import { FOCUS_MS, GLIDE_MS } from "../stage/Sprite";
import { CAMERA_MS, type Rect, stageRect, type StageState } from "../stage/StageRenderer";
import { EASINGS } from "../stage/tween";
import { plain } from "../text";
import { groundOf, motion } from "../theme";
import { FrameContext, useInsets } from "../ui";
import { type DialogueBoxProps, draftOf, ends, MoreMark, Room, type Shown, useShown, wholeRows, wordPresses, wordsHeight } from "./Dialogue";
import { Face, faceKey } from "./Face";
import { QuickBar } from "./QuickBar";
import { REEL_MOTION, useReel } from "./reel";
import { placeOfBubble, sideOf, type Spot, spotOf, type Tail, TAIL } from "./spot";

/** How much of the foot of the stage the row of actions takes that stands there by itself. */
export const FOOT = 60;
/** Between a bubble and the edge of the stage. */
const EDGE = 20;
/** How wide a bubble gets, and what is told in none. */
const [WIDEST, TOLD] = [440, 760];
/** How much of the stage's height the words of one may take. */
const HIGHEST = 0.5;
/** The room around the words, and the height of a name over them. */
const [ASIDE, ABOVE, NAME] = [20, 14, 26];
/** The face of somebody who is not on the stage. */
const FACE = 72;

/** The quick actions at the foot of the stage, on a ground of their own. */
export function Foot(props: { player: Player; drawn?: boolean }) {
  const insets = useInsets();
  return (
    <View class="absolute inset-x-0 bottom-0" style={{ pointerEvents: "box-none", paddingBottom: Math.max(4, insets().bottom) }}>
      <QuickBar player={props.player} drawn={props.drawn} ground />
    </View>
  );
}

/** Width over height of the pictures of sprites, as far as anybody asked. */
const aspects = new Map<string, number>();

/** The shape of the sprite of `who`, once it is known. */
function useAspect(player: Player, who: () => string | null) {
  const aspect = signal(FIGURE_ASPECT);
  effect(() => {
    const character = player.stage()?.snapshot.characters.find(({ id }) => id === who());
    const shape = character?.model && shapeOf(player.file(character.model.file));
    if (shape != null) {
      aspect.set(shape);
      return;
    }
    const layer = character?.layers[0];
    if (layer === undefined) return;
    const known = aspects.get(layer);
    if (known !== undefined) {
      aspect.set(known);
      return;
    }
    Image.getSize(player.url(layer)).then(
      ({ width, height }) => {
        if (height === 0) return;
        aspects.set(layer, width / height);
        aspect.set(width / height);
      },
      () => {},
    );
  });
  return aspect;
}

/** How the stage gets `who` to where they are now: in no time where it does not move them. */
function passage({ cues, instant }: StageState, who: string): { duration: number; ease: string } {
  if (instant || reduceMotion()) return { duration: 0, ease: "linear" };
  const walk = cues.find((cue): cue is StageCue & { cue: "move" } => cue.cue === "move" && cue.character === who);
  if (walk !== undefined) return { duration: walk.duration_ms, ease: walk.ease };
  const camera = cues.find((cue) => cue.cue === "camera");
  return { duration: camera?.cue === "camera" ? camera.duration_ms : cues.length > 0 ? GLIDE_MS : FOCUS_MS, ease: "ease_in_out" };
}

interface SaidProps extends DialogueBoxProps {
  shown: Shown;
  /** Who says it; `null` while the story is told. */
  speaker: Speaker | null;
}

/** What is said beside who says it: `@mode bubble`. What nobody on the stage says stands at its foot. */
export function Bubbles(props: DialogueBoxProps) {
  const { player } = props;
  const shown = useShown(player);
  return (
    <View class="absolute inset-0" style={{ pointerEvents: "box-none" }}>
      <Each of={shown() ? [shown()!] : []} key={({ speaker }) => speaker?.id ?? speaker?.name ?? ""}>
        {(item) => <Said {...props} shown={item()} speaker={item().speaker} />}
      </Each>
      <Foot player={player} drawn={props.rehearsal} />
    </View>
  );
}

function Said(props: SaidProps) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  const who = () => props.speaker?.id ?? null;
  const aspect = useAspect(player, who);
  const card = (id: string) => player.game().cast.find((card) => card.id === id);
  const stage = (): Rect => {
    const { width, height } = player.game().stage;
    return stageRect(frame().width, frame().height, width / height);
  };
  const spotOn = (id: string): Spot | null => {
    const state = player.stage();
    const view = player.game().stage.fit_mode === "cover_safe" ? frame() : stage();
    return state && spotOf(state.snapshot, id, card(id)?.bubble ?? [0.5, 0.16], aspect(), stage(), view);
  };
  const speaker = computed(() => {
    const id = who();
    return id === null ? null : spotOn(id);
  });
  const area = (): Rect => {
    const { left, right, top } = insets();
    const [x, y] = [Math.max(EDGE, left), Math.max(EDGE, top)];
    return { x, y, width: frame().width - x - Math.max(EDGE, right), height: frame().height - y - FOOT };
  };
  return (
    <If when={speaker()} else={<Told {...props} />}>
      {(spot) => <Bubble {...props} spot={spot()} others={othersOf(player, who(), spotOn)} area={area()} />}
    </If>
  );
}

/** Everybody else on the stage. */
function othersOf(player: Player, who: string | null, spot: (id: string) => Spot | null): Spot[] {
  const characters = player.stage()?.snapshot.characters ?? [];
  return characters.flatMap(({ id }) => (id === who ? [] : (spot(id) ?? [])));
}

interface BubbleProps extends SaidProps {
  spot: Spot;
  others: readonly Spot[];
  area: Rect;
}

/** A bubble with its tail toward who speaks. It goes with them, and with the camera. */
function Bubble(props: BubbleProps) {
  const { player } = props;
  const size = signal({ width: 0, height: 0 });
  const side = computed(() => sideOf(props.spot, props.others, props.area));
  const place = computed(() => placeOfBubble(props.spot, side().tail, size(), props.area));
  const [x, y, tail] = [createAnimatedValue(0), createAnimatedValue(0), createAnimatedValue(0)];
  let seen: StageState | null = null;
  let there = false;
  effect(() => {
    const state = player.stage();
    const to = place();
    // Only what the stage moves glides. A bubble that grows for the next line is in its place at once.
    const moved = there && state !== null && state !== seen;
    seen = state;
    there = size().width > 0;
    const { duration, ease } = moved ? passage(state, untracked(() => props.speaker?.id ?? "")) : { duration: 0, ease: "linear" };
    const go = (value: AnimatedValue, at: number) => {
      if (duration === 0) value.set(at);
      else if (ease === "spring") void value.spring(at, { stiffness: 180, damping: 18 });
      else void value.timing(at, { duration, easing: EASINGS[ease] ?? "easeInOut" });
    };
    go(x, to.x);
    go(y, to.y);
    go(tail, to.tail);
  });
  const moves = createMotion({
    enter: reduceMotion() ? "fadeIn" : { keyframes: { opacity: [0, 1], scale: [0.94, 1] }, spring: motion.settle },
    ignoreReduceMotion: true,
  });
  const origin = () => {
    const at = place().tail;
    return side().tail === "top" ? `${at}px 0%` : `${side().tail === "left" ? 0 : 100}% ${at}px`;
  };
  const most = () => Math.min(WIDEST, side().room);
  const builtIn = () => <Words {...props} name={props.speaker} aside={ASIDE} />;
  return (
    <View
      testID="bubble"
      class="absolute left-0 top-0"
      onLayout={({ bounds }) => size.set({ width: bounds.size.width, height: bounds.size.height })}
      style={{ pointerEvents: "box-none", maxWidth: most(), transform: [{ translateX: x }, { translateY: y }], visibility: size().width > 0 ? "visible" : "hidden" }}
    >
      <View style={{ pointerEvents: "box-none", opacity: moves.opacity as AnimatedNode, transform: moves.transform, transformOrigin: origin() }}>
        {player.custom.bubble === null ? (
          <>
            {builtIn()}
            <TailView player={player} side={side().tail} at={tail} />
          </>
        ) : (
          <OwnPart player={player} part="bubble" fallback={builtIn}>
            <OwnBubble {...props} tail={() => ({ side: side().tail, at: place().tail })} />
          </OwnPart>
        )}
      </View>
    </View>
  );
}

/** What is told, and what somebody says who is not on the stage. */
function Told(props: SaidProps) {
  const { player } = props;
  const frame = FrameContext();
  const face = () => props.shown.face;
  cleanup(() => props.onHeight?.(0));
  const builtIn = () => (
    <View class="flex-row items-end gap-3" style={{ pointerEvents: "box-none" }}>
      <Each of={face() ? [face()!] : []} key={faceKey}>
        {(who) => (
          <View class="pointer-events-none">
            <Face player={player} face={who()} size={FACE} />
          </View>
        )}
      </Each>
      <View class="shrink" style={{ pointerEvents: "box-none" }}>
        <Words {...props} name={props.speaker} aside={ASIDE + 4} />
      </View>
    </View>
  );
  return (
    <View class="absolute inset-x-0 items-center" style={{ pointerEvents: "box-none", bottom: FOOT }}>
      <View testID="told" onLayout={({ bounds }) => props.onHeight?.(bounds.size.height)} style={{ pointerEvents: "box-none", maxWidth: Math.min(TOLD, frame().width - 2 * EDGE) }}>
        {player.custom.bubble === null ? (
          builtIn()
        ) : (
          <OwnPart player={player} part="bubble" fallback={builtIn}>
            <OwnBubble {...props} tail={() => null} />
          </OwnPart>
        )}
      </View>
    </View>
  );
}

/** The bubble the game brings. The player puts it where it belongs. */
function OwnBubble(props: SaidProps & { tail: () => { side: Tail; at: number } | null }) {
  const { player } = props;
  const Own = player.custom.bubble!;
  return (
    <Own
      {...partProps(player, FrameContext())}
      speaker={() => props.speaker}
      words={(style) => (
        <Each of={[props.shown]} key={(item) => item.key}>
          {(item) => item().line(style)}
        </Each>
      )}
      text={() => plain(props.shown.runs)}
      finished={() => ends(player)}
      read={() => player.read()}
      opacity={() => player.preferences().box_opacity}
      tail={props.tail}
    />
  );
}

/** The ground of a bubble with the name and the words on it. */
function Words(props: SaidProps & { name: Speaker | null; aside: number }): JSX.Element {
  const { player } = props;
  const frame = FrameContext();
  const row = () => wordsHeight(player, 1);
  const most = () => wholeRows(player, Math.max(row(), frame().height * HIGHEST));
  const reel = useReel(player, { room: most, step: row });
  const words = () => ({ top: ABOVE + (props.name ? NAME : 0), left: props.aside, right: props.aside, bottom: ABOVE });
  const look = () => groundOf(player.game().theme, player.preferences().box_opacity);
  return (
    <View
      class="min-w-24 rounded-(--radius-lg) border shadow-lg"
      style={{ ...look(), pointerEvents: "box-none", paddingTop: ABOVE, paddingBottom: ABOVE, paddingHorizontal: props.aside }}
    >
      <If when={props.name}>
        {(who) => (
          <View class="pointer-events-none flex-row items-center gap-2" style={{ height: NAME }}>
            <If when={who().color}>{(color) => <View class="size-2 rounded-full" style={{ backgroundColor: color() }} />}</If>
            <Text class="shrink text-base font-semibold text-dialogue-muted" style={{ numberOfLines: 1 }}>
              {who().name}
            </Text>
          </View>
        )}
      </If>
      <View
        class={reel.over() > 0 ? "-mx-2 overflow-hidden px-2" : ""}
        style={{ pointerEvents: wordPresses(player, props.rehearsal), ...(reel.over() > 0 ? { height: most() } : {}) }}
      >
        <View
          onLayout={({ bounds }) => reel.measure(bounds.size.height)}
          class="motion-reduce:duration-0"
          style={{ ...REEL_MOTION, transform: [{ translateY: -reel.passed() }] }}
        >
          <If when={draftOf(props.retouch) === null} else={<Room player={player} draft={draftOf(props.retouch) ?? ""} />}>
            <Each of={[props.shown]} key={(item) => item.key}>
              {(item) => item().line()}
            </Each>
          </If>
        </View>
      </View>
      <MoreMark player={player} more={reel.more()} below={-8} />
      <If when={props.retouch}>
        {(retouch) => (
          <View class="absolute inset-0 z-1" style={{ pointerEvents: "box-none" }}>
            {retouch().over(words)}
          </View>
        )}
      </If>
    </View>
  );
}

/** The tail of a bubble, at one of its sides. */
function TailView(props: { player: Player; side: Tail; at: AnimatedValue }) {
  const { length, width } = TAIL;
  const look = () => groundOf(props.player.game().theme, props.player.preferences().box_opacity);
  const flat = () => props.side === "top";
  const draw = (cx: CanvasRenderingContext2D) => {
    // Drawn as one at the left, whose tip is a little above its middle.
    if (props.side === "right") {
      cx.translate(length + 1, 0);
      cx.scale(-1, 1);
    } else if (flat()) {
      cx.rotate(Math.PI / 2);
      cx.scale(1, -1);
    }
    cx.beginPath();
    cx.moveTo(length + 1, 0);
    cx.lineTo(1, width * 0.35);
    cx.lineTo(length + 1, width);
    cx.fillStyle = look().backgroundColor;
    cx.fill();
    cx.strokeStyle = look().borderColor;
    cx.lineWidth = 1;
    cx.stroke();
  };
  const along = () => props.at.sub(width / 2);
  return (
    <Canvas
      accessibilityElementsHidden
      class="pointer-events-none absolute"
      style={
        flat()
          ? { top: -length, left: 0, width, height: length + 1, transform: [{ translateX: along() }] }
          : { top: 0, [props.side]: -length, width: length + 1, height: width, transform: [{ translateY: along() }] }
      }
      draw={draw}
    />
  );
}
