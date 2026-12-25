import { type Accessor, computed, type Edges, type JSX, signal, Text, View } from "nsh";

import { ArrangeContext, beside, layAt, type Spot, spanOf, spotOf } from "../layout";
import { OwnPart, partProps, quickActions } from "../parts";
import type { Player } from "../player";
import type { WordsStyle } from "../runtime/game-ui";
import type { FaceView, PageLine, Speaker, TextRun } from "../runtime/protocol";
import { plain } from "../text";
import { surfaceOf, textOn } from "../theme";
import type { Typewriter } from "../typewriter";
import { type Frame, FrameContext, Icon, useInsets } from "../ui";
import { BoxPicture, edgeOf } from "./BoxPicture";
import { Choices } from "./Choices";
import { Face, faceKey } from "./Face";
import { bare, wordsLook } from "./look";
import { QuickBar } from "./QuickBar";
import { REEL_MOTION, useReel } from "./reel";
import { RichText } from "./RichText";
import { Subtitle } from "./Subtitle";

/** The blur behind a surface of the theme. */
export function blur(player: Player): string {
  const { backdrop_blur_px } = player.game().theme;
  return backdrop_blur_px > 0 ? `blur(${backdrop_blur_px}px)` : "none";
}

/** The room between the edge of a picture and the words on it. */
const CLEAR = 8;

function Nameplate(props: { player: Player; speaker: Speaker }) {
  const picture = () => props.player.game().theme.boxes.nameplate;
  // On a picture of the game's own the name has the color that `nameplate_bg` asks for.
  const color = () => (picture() ? null : props.speaker.color);
  const across = () => Math.max(20, edgeOf(picture()) + CLEAR);
  return (
    <View
      class={`self-start py-1.5 ${picture() ? "" : "rounded-(--radius) bg-nameplate shadow-md"}`}
      style={{ paddingHorizontal: across(), ...(color() ? { backgroundColor: color()! } : {}) }}
    >
      <If when={picture()}>{(box) => <BoxPicture player={props.player} box={box()} />}</If>
      <Text class="text-xl font-semibold text-nameplate-foreground" style={color() ? { color: textOn(color()!) } : {}}>
        {props.speaker.name}
      </Text>
    </View>
  );
}

/** The line waits for the player: at its end, or at a pause in it. */
export const ends = (player: Player) => player.finished() || player.line()?.state() === "waiting";

/** The sign that a press goes on. */
function Mark(props: { player: Player }) {
  return (
    <View
      class={`animate-bounce motion-reduce:animate-none ${bare(props.player) ? "rounded-full bg-dialogue-ground" : ""}`}
      style={{ animationDuration: 1600 }}
    >
      <Icon name="more" class="tint-dialogue-foreground" />
    </View>
  );
}

/** Says that the line is over. It keeps its place while hidden, so the text never moves for it. */
function EndMark(props: { player: Player }) {
  return (
    <View class="ps-1.5" style={{ visibility: ends(props.player) ? "visible" : "hidden" }} accessibilityElementsHidden>
      <Mark player={props.player} />
    </View>
  );
}

/** Says that a line goes on below, at the foot of the words. */
export function MoreMark(props: { player: Player; more: boolean; below: number }) {
  return (
    <If when={props.more && ends(props.player)}>
      <View class="pointer-events-none absolute inset-x-0 items-center" style={{ bottom: props.below }} accessibilityElementsHidden>
        <Mark player={props.player} />
      </View>
    </If>
  );
}

export interface LineProps {
  player: Player;
  /** A line that is shown whole, such as the one a menu answers. */
  settled?: PageLine;
  typewriter?: Typewriter;
  /** The same in the player's second language. */
  subtitle?: readonly TextRun[];
  /** The player had read it before. */
  read?: boolean;
  /** The looks a box of the game's own asks for. */
  style?: WordsStyle;
}

export function Line(props: LineProps) {
  const { player } = props;
  const theme = () => player.game().theme;
  const runs = () => props.settled?.runs ?? props.typewriter?.runs ?? [];
  const size = () => (props.style?.size ?? theme().dialogue_font_size) * player.textScale;
  const color = () => props.style?.color ?? (props.read ? "text-dialogue-read" : "text-dialogue-foreground");
  const onTerm = (key: string, shown: boolean) => {
    if (!shown) {
      player.press();
      return;
    }
    const here = player.termsHere();
    player.look(key, here.includes(key) ? here : [key]);
  };
  return (
    <View>
      <View accessible accessibilityLabel={plain(runs())} accessibilityLiveRegion={props.typewriter ? "polite" : "none"}>
        <RichText
          runs={runs()}
          typewriter={props.typewriter}
          size={size()}
          lineHeight={props.style?.lineHeight ?? theme().line_height}
          color={color()}
          end={props.typewriter && props.style?.mark !== false ? <EndMark player={player} /> : null}
          look={wordsLook(player)}
          onTerm={onTerm}
        />
      </View>
      <Subtitle
        runs={props.subtitle ?? props.settled?.subtitle}
        size={size()}
        color={props.style?.color}
        look={wordsLook(player)}
        onTerm={onTerm}
      />
    </View>
  );
}

/** Lets who writes the game change the words of the beat where they stand. */
export interface Retouch {
  /**
   * Lies over what is said, for as long as that is there. `words` is how far in the words are, in interface points:
   * what is left above them, or else below them, is free while they are typed.
   */
  over: (words: Accessor<Edges>) => JSX.Element;
  /** The words as they are being typed in `over`; `null` while nobody types. */
  draft: () => string | null;
}

export const draftOf = (retouch: Retouch | undefined) => retouch?.draft() ?? null;

/** The room that words take which are typed over it: whoever types them sees them, and their box grows with them. */
export function Room(props: { player: Player; draft: string; below?: number }) {
  const theme = () => props.player.game().theme;
  const size = () => theme().dialogue_font_size * props.player.textScale;
  return (
    <Text
      accessibilityElementsHidden
      style={{ visibility: "hidden", fontSize: size(), lineHeight: size() * theme().line_height, marginBottom: props.below ?? 0 }}
    >
      {/* An empty last line counts too. */}
      {`${props.draft}\u200b`}
    </Text>
  );
}

export interface Shown {
  key: unknown;
  speaker: Speaker | null;
  face: FaceView | null;
  runs: readonly TextRun[];
  line: (style?: WordsStyle) => JSX.Element;
}

/** What the box shows: the line being written, or the one a menu answers. */
function current(player: Player): Shown | null {
  const view = player.view();
  if (view === null) return null;
  const { beat } = view;
  const typewriter = player.line();
  if (beat.type === "line" && typewriter !== null) {
    const line = (style?: WordsStyle) => (
      <Line player={player} typewriter={typewriter} subtitle={beat.subtitle} read={view.seen} style={style} />
    );
    return { key: typewriter, speaker: beat.speaker, face: beat.face ?? null, runs: beat.runs, line };
  }
  if (beat.type === "choice" && beat.prompt !== null) {
    const { prompt } = beat;
    const read = player.read();
    return {
      key: beat,
      speaker: prompt.speaker,
      face: beat.face ?? null,
      runs: prompt.runs,
      line: (style) => <Line player={player} settled={prompt} read={read} style={style} />,
    };
  }
  return null;
}

export interface DialogueBoxProps {
  player: Player;
  rehearsal?: boolean;
  retouch?: Retouch;
  /** Hears how much of the foot of the stage it takes. */
  onHeight?: (height: number) => void;
}

/** The row of the nameplate, the edge of the box under it, and how far below that the words begin. */
const [NAMEPLATE, BORDER, ABOVE] = [44, 1, 30];
/** What is under the words: their distance from the row of actions, that row, and the edge of the stage. */
const [BELOW, ACTIONS, APART] = [14, 44, 20];
/** Between a face and the words beside it, and between it and the row of actions. */
const [ASIDE, FOOT] = [20, 6];
/** How much of a narrow box a face may take. */
const FACE_MOST = 0.24;

/** The words take presses only for those that lead to the glossary, and never in a picture of the interface. */
export const wordPresses = (player: Player, drawn: boolean | undefined) => (player.game().glossary && !drawn ? "box-none" : "none");

/** What the box keeps to. In an upright window that is always the foot; one in the middle makes way for a menu. */
export function boxSpot(player: Player, frame: Frame): Spot {
  const spot = spotOf(player.game().theme, "dialogue", frame, frame);
  if (frame.compact) return { x: "center", y: "end", dx: 0, dy: APART, width: Math.max(0, frame.width - 24) };
  if (spot.y !== "center" || player.view()?.beat.type !== "choice") return spot;
  // Beside the options it can stay.
  const options = spanOf(spotOf(player.game().theme, "choices", frame, frame), frame.width);
  return beside(spanOf(spot, frame.width), options) ? spot : { ...spot, y: "start", dy: APART };
}

export const wordsHeight = (player: Player, lines: number, scale = player.textScale) => {
  const { dialogue_font_size, line_height } = player.game().theme;
  return dialogue_font_size * scale * line_height * lines;
};

/** All of the box but its words. */
const AROUND = NAMEPLATE + BORDER + ACTIONS;
/** How much of the stage's height a box may take that has many or large words, alone and beside a menu. */
const [ALONE, BESIDE] = [0.94, 0.45];

/** As much of `room` as whole rows fill, so that none is cut through. */
export function wholeRows(player: Player, room: number): number {
  const row = wordsHeight(player, 1);
  return Math.max(1, Math.floor(room / row + 0.01)) * row;
}

/**
 * How high the words may stand in a frame of this height, with `around` above and below them. What a theme asks for at
 * the size it was made for is always there.
 */
function mostWords(player: Player, height: number, lines: number, around: number, apart: number): number {
  const share = player.view()?.beat.type === "choice" && player.textScale > 1 ? BESIDE : ALONE;
  return wholeRows(player, Math.max(wordsHeight(player, lines, 1), height * share - AROUND - apart - around));
}


/** How much of the stage's height the box takes, before it is there to be measured. */
export function boxHeight(player: Player, frame: Frame): number {
  const { dialogue_lines } = player.game().theme;
  const [around, apart] = [ABOVE + BELOW, Math.max(0, boxSpot(player, frame).dy)];
  return AROUND + apart + around + Math.min(wordsHeight(player, dialogue_lines), mostWords(player, frame.height, dialogue_lines, around, apart));
}

/** What is said now, or was last: the words stay while their box goes away. */
export function useShown(player: Player): Accessor<Shown | null> {
  let last: Shown | null = null;
  return computed(() => (last = current(player) ?? last));
}

/** The dialogue, in the game's own box if it has one. */
export function DialogueBox(props: DialogueBoxProps) {
  const { player } = props;
  const Own = player.custom.dialogue;
  if (Own === null) return <Box {...props} />;
  const own = partProps(player, FrameContext());
  const shown = useShown(player);
  const words = (style?: WordsStyle) => (
    <Each of={shown() ? [shown()!] : []} key={(item) => item.key}>
      {(item) => item().line(style)}
    </Each>
  );
  return (
    <OwnPart player={player} part="dialogue" fallback={() => <Box {...props} />}>
      <Own
        {...own}
        speaker={() => shown()?.speaker ?? null}
        words={words}
        face={() => {
          const face = shown()?.face ?? null;
          return face && ((size) => <Face player={player} face={face} size={size} />);
        }}
        text={() => plain(shown()?.runs ?? [])}
        finished={() => ends(player)}
        read={() => player.read()}
        opacity={() => player.preferences().box_opacity}
        actions={() => quickActions(player)}
      />
    </OwnPart>
  );
}

/** The dialogue box at the foot of the stage. */
function Box(props: DialogueBoxProps) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  const shown = useShown(player);
  const theme = () => player.game().theme;
  const picture = () => theme().boxes.dialogue;
  const edge = () => edgeOf(picture());
  const lines = () => theme().dialogue_lines + (frame().compact ? 2 : 0);
  const inset = () => Math.max(frame().compact ? 24 : 44, edge() + CLEAR);
  const above = () => Math.max(ABOVE, edge() + CLEAR);
  const face = computed(() => shown()?.face ?? null);
  const faceSize = () => Math.min(theme().face_size_px, frame().width * FACE_MOST);
  /** The room the face takes from the words, at the side it stands on. */
  const aside = (side: "left" | "right") => (face() !== null && theme().face_side === side ? faceSize() + ASIDE : 0);
  const words = () => ({
    top: NAMEPLATE + BORDER + above(),
    left: BORDER + inset() + aside("left"),
    right: BORDER + inset() + aside("right"),
    bottom: 0,
  });
  const arrange = ArrangeContext();
  const spot = computed(() => boxSpot(player, frame()));
  /** The room between the box and the edge of the stage it is at. */
  const lying = () => {
    const at = layAt(spot());
    if (frame().compact) return { ...at, paddingBottom: Math.max(12, insets().bottom) };
    if (spot().y === "end") return at;
    // Nothing is above the name of one at the top, and what is chosen keeps off its foot.
    return { ...at, paddingTop: spot().y === "start" ? Math.max(0, spot().dy - APART) : 0, paddingBottom: APART };
  };
  const around = () => above() + BELOW;
  const most = () => mostWords(player, frame().height, lines(), around(), Math.max(0, spot().dy));
  /** The name on the upper edge of the box. */
  const named = () => spotOf(theme(), "nameplate", { compact: false }, { width: spot().width, height: 0 });
  const reel = useReel(player, { room: most, step: () => wordsHeight(player, 1) });
  const look = () => surfaceOf(theme(), player.preferences().box_opacity);
  return (
    <View
      onLayout={({ bounds }) => props.onHeight?.(bounds.size.height)}
      class={`absolute inset-x-0 ${spot().y === "end" ? "bottom-0" : spot().y === "start" ? "top-0" : "inset-y-0"}`}
      style={{ pointerEvents: "box-none", ...lying() }}
    >
      <View style={{ pointerEvents: "box-none", width: spot().width }}>
        <View
          class="z-1 justify-end"
          style={{
            pointerEvents: arrange === null ? "none" : "box-none",
            height: NAMEPLATE,
            marginLeft: aside("left"),
            marginRight: aside("right"),
            alignItems: named().x === "start" ? "flex-start" : named().x === "end" ? "flex-end" : "center",
            transform: [{ translateX: named().x === "end" ? -named().dx : named().dx }, { translateY: named().dy }],
          }}
        >
          <Each of={shown()?.speaker ? [shown()!.speaker!] : []} key={(speaker) => speaker.name}>
            {(speaker) => (
              <View class="translate-y-3.5">
                <Nameplate player={player} speaker={speaker()} />
                {arrange?.over("nameplate", () => ({ width: spot().width - aside("left") - aside("right"), height: 0 }))}
              </View>
            )}
          </Each>
        </View>
        <View
          class={`border ${picture() ? "border-transparent" : `rounded-(--radius-lg) ${look().class}`}`}
          style={{ pointerEvents: "box-none", ...(picture() ? {} : look().style), paddingBottom: edge() }}
        >
          <If when={picture()}>
            {(box) => (
              <View class="pointer-events-none absolute inset-0" style={{ opacity: player.preferences().box_opacity }}>
                <BoxPicture player={player} box={box()} />
              </View>
            )}
          </If>
          <Each of={face() ? [face()!] : []} key={faceKey}>
            {(who) => (
              <View
                class="pointer-events-none absolute"
                style={{ bottom: edge() + ACTIONS + FOOT, [theme().face_side]: inset() }}
              >
                <Face player={player} face={who()} size={faceSize()} />
              </View>
            )}
          </Each>
          <View
            style={{
              pointerEvents: wordPresses(player, props.rehearsal),
              paddingTop: above(),
              paddingBottom: BELOW,
              paddingLeft: inset() + aside("left"),
              paddingRight: inset() + aside("right"),
            }}
          >
            <View
              class={reel.over() > 0 ? "-mx-2 overflow-hidden px-2" : ""}
              style={reel.over() > 0 ? { height: most() } : { minHeight: Math.min(wordsHeight(player, lines()), most()) }}
            >
              <View
                onLayout={({ bounds }) => reel.measure(bounds.size.height)}
                class="motion-reduce:duration-0"
                style={{ ...REEL_MOTION, transform: [{ translateY: -reel.passed() }] }}
              >
                <If when={draftOf(props.retouch) === null} else={<Room player={player} draft={draftOf(props.retouch) ?? ""} />}>
                  <Each of={shown() ? [shown()!] : []} key={(item) => item.key}>
                    {(item) => item().line()}
                  </Each>
                </If>
              </View>
            </View>
          </View>
          <MoreMark player={player} more={reel.more()} below={edge() + ACTIONS} />
          <View style={{ pointerEvents: "box-none", paddingHorizontal: edge() / 2 }}>
            <QuickBar player={player} drawn={props.rehearsal} />
          </View>
        </View>
        {arrange && (
          <View class="absolute inset-x-0 bottom-0" style={{ pointerEvents: "box-none", top: NAMEPLATE }}>
            {arrange.over("dialogue", () => ({ ...frame(), top: NAMEPLATE - APART }))}
          </View>
        )}
        <If when={props.retouch}>
          {(retouch) => (
            <View class="absolute inset-0 z-1" style={{ pointerEvents: "box-none" }}>
              {retouch().over(words)}
            </View>
          )}
        </If>
      </View>
    </View>
  );
}

/** How high a note under the newest line of a page is, in the window's own points. */
const NOTE = 28;
/** The room under the words of a page. */
const PAGE_FOOT = 24;

/** The full-screen page of `@mode nvl`: earlier lines stay above the current one. */
export function DialoguePage(props: { player: Player; rehearsal?: boolean; retouch?: Retouch }) {
  const { player } = props;
  const frame = FrameContext();
  const page = () => player.view()?.page ?? [];
  const typewriter = () => player.line();
  // The page ends with the current line, which the typewriter writes.
  const newest = (): PageLine => page().at(-1) ?? { speaker: null, runs: [] };
  const beat = () => player.view()?.beat;
  const below = () => NOTE / frame().scale;
  const words = () => ({ top: 0, left: 12, right: 12, bottom: below() });
  const speaker = (line: () => PageLine) => (
    <If when={line().speaker}>{(who) => <Text class="pb-0.5 text-base font-semibold text-dialogue-muted">{who().name}</Text>}</If>
  );
  const height = signal(Number.POSITIVE_INFINITY);
  const name = signal(0);
  /** The name over the newest line. */
  const named = () => (newest().speaker ? name() : 0);
  const rows = () => (Number.isFinite(height()) ? wholeRows(player, height() - named()) : height());
  const reel = useReel(player, { room: rows, step: () => wordsHeight(player, 1) });
  const look = () => surfaceOf(player.game().theme, player.preferences().box_opacity);
  /** Where a line is higher than the page, the cut goes around the rows of it that show. */
  const cut = () => beat()?.type === "line" && reel.over() > 0;
  return (
    <View
      class="absolute inset-0 justify-end"
      style={{
        pointerEvents: "box-none",
        backgroundColor: look().style.backgroundColor,
        backdropFilter: look().style.backdropFilter,
        paddingHorizontal: frame().compact ? 24 : 120,
        paddingTop: 48,
        paddingBottom: 16,
      }}
    >
      {/* The newest line is always in sight; what no longer fits leaves at the top. */}
      <View class="-mx-3 flex-1" style={{ pointerEvents: "box-none" }} onLayout={({ bounds }) => height.set(bounds.size.height - PAGE_FOOT)}>
        <View
          class="flex-1 justify-end overflow-hidden px-3"
          style={{
            pointerEvents: "box-none",
            ...(cut() ? { marginTop: height() - rows() - (reel.passed() === 0 ? named() : 0), marginBottom: PAGE_FOOT } : {}),
          }}
        >
          <View
            class="gap-4 motion-reduce:duration-0"
            style={{
              pointerEvents: "box-none",
              minHeight: "100%",
              paddingBottom: cut() ? 0 : PAGE_FOOT,
              // A line higher than the page starts at the top of it.
              ...REEL_MOTION,
              transform: [{ translateY: beat()?.type === "line" ? reel.over() - reel.passed() : 0 }],
            }}
          >
            <Each of={page().slice(0, -1)} key="index">
              {(line, index) => (
                <View style={{ pointerEvents: wordPresses(player, props.rehearsal) }}>
                  {speaker(line)}
                  <Line player={player} settled={line()} read={player.readOnPage(index())} />
                </View>
              )}
            </Each>
            <If when={page().length > 0}>
              <View style={{ pointerEvents: "box-none" }}>
                <View class="pointer-events-none" onLayout={({ bounds }) => name.set(bounds.size.height)}>
                  {speaker(newest)}
                </View>
                <View style={{ pointerEvents: "box-none" }} onLayout={({ bounds }) => reel.measure(bounds.size.height)}>
                  <View style={{ pointerEvents: wordPresses(player, props.rehearsal) }}>
                    <If
                      when={draftOf(props.retouch) === null}
                      else={<Room player={player} draft={draftOf(props.retouch) ?? ""} below={below()} />}
                    >
                      <If when={typewriter() === null}>
                        <Line player={player} settled={newest()} read={player.readOnPage(page().length - 1)} />
                      </If>
                      <Each of={typewriter() ? [typewriter()!] : []} key={(item) => item}>
                        {(item) => (
                          <Line player={player} typewriter={item()} subtitle={newest().subtitle} read={player.readOnPage(page().length - 1)} />
                        )}
                      </Each>
                    </If>
                  </View>
                  <If when={props.retouch}>
                    {(retouch) => (
                      <View class="absolute -inset-x-3 inset-y-0" style={{ pointerEvents: "box-none" }}>
                        {retouch().over(words)}
                      </View>
                    )}
                  </If>
                </View>
              </View>
            </If>
            {/* The game's own list of choices stands over the page instead. */}
            <If when={beat()?.type === "choice" && player.custom.choices === null}>
              <Choices player={player} inline rehearsal={props.rehearsal} />
            </If>
          </View>
        </View>
        <MoreMark player={player} more={reel.more()} below={0} />
      </View>
      <QuickBar player={player} drawn={props.rehearsal} />
    </View>
  );
}
