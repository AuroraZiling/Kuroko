import { type Accessor, computed, type Edges, type JSX, Text, View } from "nsh";

import { OwnPart, partProps, quickActions } from "../parts";
import type { Player } from "../player";
import type { WordsStyle } from "../runtime/game-ui";
import type { PageLine, Speaker, TextRun } from "../runtime/protocol";
import { plain } from "../text";
import { textOn } from "../theme";
import type { Typewriter } from "../typewriter";
import { FrameContext, Icon, useInsets } from "../ui";
import { Choices } from "./Choices";
import { QuickBar } from "./QuickBar";
import { RichText } from "./RichText";
import { Subtitle } from "./Subtitle";

/** The blur behind a surface of the theme. */
export function blur(player: Player): string {
  const { backdrop_blur_px } = player.game().theme;
  return backdrop_blur_px > 0 ? `blur(${backdrop_blur_px}px)` : "none";
}

function Nameplate(props: { speaker: Speaker }) {
  const color = () => props.speaker.color;
  return (
    <View
      class="self-start rounded-(--radius) bg-nameplate px-5 py-1.5 shadow-md"
      style={color() ? { backgroundColor: color()! } : {}}
    >
      <Text class="text-xl font-semibold text-nameplate-foreground" style={color() ? { color: textOn(color()!) } : {}}>
        {props.speaker.name}
      </Text>
    </View>
  );
}

/** The line waits for the player: at its end, or at a pause in it. */
const ends = (player: Player) => player.finished() || player.line()?.state() === "waiting";

/** The mark that says the line is over. It keeps its place while hidden, so the text never moves for it. */
function EndMark(props: { player: Player }) {
  return (
    <View class="pl-1.5" style={{ visibility: ends(props.player) ? "visible" : "hidden" }} accessibilityElementsHidden>
      <View class="animate-bounce motion-reduce:animate-none" style={{ animationDuration: 1600 }}>
        <Icon name="more" class="tint-dialogue-foreground" />
      </View>
    </View>
  );
}

interface LineProps {
  player: Player;
  /** A line that is shown whole, such as the one a menu answers. */
  settled?: PageLine;
  typewriter?: Typewriter;
  /** The same in the player's second language. */
  subtitle?: readonly TextRun[];
  /** The looks a box of the game's own asks for. */
  style?: WordsStyle;
}

function Line(props: LineProps) {
  const { player } = props;
  const theme = () => player.game().theme;
  const runs = () => props.settled?.runs ?? props.typewriter?.runs ?? [];
  const size = () => props.style?.size ?? theme().dialogue_font_size;
  return (
    <View>
      <View accessible accessibilityLabel={plain(runs())} accessibilityLiveRegion={props.typewriter ? "polite" : "none"}>
        <RichText
          runs={runs()}
          typewriter={props.typewriter}
          size={size()}
          lineHeight={props.style?.lineHeight ?? theme().line_height}
          color={props.style?.color ?? "text-dialogue-foreground"}
          end={props.typewriter && props.style?.mark !== false ? <EndMark player={player} /> : null}
        />
      </View>
      <Subtitle runs={props.subtitle ?? props.settled?.subtitle} size={size()} color={props.style?.color} />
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

const draftOf = (retouch: Retouch | undefined) => retouch?.draft() ?? null;

/** The room that words take which are typed over it: whoever types them sees them, and their box grows with them. */
function Room(props: { player: Player; draft: string; below?: number }) {
  const theme = () => props.player.game().theme;
  const size = () => theme().dialogue_font_size;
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

interface Shown {
  key: unknown;
  speaker: Speaker | null;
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
    const line = (style?: WordsStyle) => <Line player={player} typewriter={typewriter} subtitle={beat.subtitle} style={style} />;
    return { key: typewriter, speaker: beat.speaker, runs: beat.runs, line };
  }
  if (beat.type === "choice" && beat.prompt !== null) {
    const { prompt } = beat;
    return { key: beat, speaker: prompt.speaker, runs: prompt.runs, line: (style) => <Line player={player} settled={prompt} style={style} /> };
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

/** What is said now, or was last: the words stay while their box goes away. */
function useShown(player: Player): Accessor<Shown | null> {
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
        text={() => plain(shown()?.runs ?? [])}
        finished={() => ends(player)}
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
  const lines = () => (frame().compact ? 5 : 3);
  const inset = () => (frame().compact ? 24 : 44);
  const words = () => ({ top: NAMEPLATE + BORDER + ABOVE, left: BORDER + inset(), right: BORDER + inset(), bottom: 0 });
  const height = () => player.game().theme.dialogue_font_size * player.game().theme.line_height * lines();
  return (
    <View
      onLayout={({ bounds }) => props.onHeight?.(bounds.size.height)}
      class="absolute inset-x-0 bottom-0 items-center"
      style={{ pointerEvents: "box-none", paddingHorizontal: frame().compact ? 12 : 60, paddingBottom: frame().compact ? Math.max(12, insets().bottom) : 20 }}
    >
      <View class="w-full max-w-290" style={{ pointerEvents: "box-none" }}>
        <View class="pointer-events-none z-1 justify-end px-6" style={{ height: NAMEPLATE }}>
          <Each of={shown()?.speaker ? [shown()!.speaker!] : []} key={(speaker) => speaker.name}>
            {(speaker) => (
              <View class="translate-y-3.5">
                <Nameplate speaker={speaker()} />
              </View>
            )}
          </Each>
        </View>
        <View
          class="rounded-(--radius-lg) border border-dialogue-border bg-dialogue shadow-lg"
          style={{ pointerEvents: "box-none", backdropFilter: blur(player) }}
        >
          <View
            class="pointer-events-none"
            style={{ minHeight: height() + 44, paddingTop: ABOVE, paddingBottom: 14, paddingHorizontal: inset() }}
          >
            <If when={draftOf(props.retouch) === null} else={<Room player={player} draft={draftOf(props.retouch) ?? ""} />}>
              <Each of={shown() ? [shown()!] : []} key={(item) => item.key}>
                {(item) => item().line()}
              </Each>
            </If>
          </View>
          <QuickBar player={player} drawn={props.rehearsal} />
        </View>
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
  return (
    <View
      class="absolute inset-0 justify-end bg-dialogue"
      style={{ pointerEvents: "box-none", backdropFilter: blur(player), paddingHorizontal: frame().compact ? 24 : 120, paddingTop: 48, paddingBottom: 16 }}
    >
      {/* The newest line is always in sight; what no longer fits leaves at the top. */}
      <View class="-mx-3 flex-1 justify-end overflow-hidden px-3" style={{ pointerEvents: "box-none" }}>
        <View class="gap-4 pb-6" style={{ pointerEvents: "box-none", minHeight: "100%" }}>
          <Each of={page().slice(0, -1)} key="index">
            {(line) => (
              <View class="pointer-events-none">
                {speaker(line)}
                <Line player={player} settled={line()} />
              </View>
            )}
          </Each>
          <If when={page().length > 0}>
            <View style={{ pointerEvents: "box-none" }}>
              {speaker(newest)}
              <View style={{ pointerEvents: "box-none" }}>
                <View class="pointer-events-none">
                  <If
                    when={draftOf(props.retouch) === null}
                    else={<Room player={player} draft={draftOf(props.retouch) ?? ""} below={below()} />}
                  >
                    <If when={typewriter() === null}>
                      <Line player={player} settled={newest()} />
                    </If>
                    <Each of={typewriter() ? [typewriter()!] : []} key={(item) => item}>
                      {(item) => <Line player={player} typewriter={item()} subtitle={newest().subtitle} />}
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
      <QuickBar player={player} drawn={props.rehearsal} />
    </View>
  );
}
