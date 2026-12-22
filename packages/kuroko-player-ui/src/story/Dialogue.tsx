import { computed, type JSX, Text, View } from "nsh";

import type { Player } from "../player";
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

/** The mark that says the line is over. It keeps its place while hidden, so the text never moves for it. */
function EndMark(props: { player: Player; size: number }) {
  const shows = () => props.player.finished() || props.player.line()?.state() === "waiting";
  return (
    <View class="pl-1.5" style={{ visibility: shows() ? "visible" : "hidden" }} accessibilityElementsHidden>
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
}

function Line(props: LineProps) {
  const { player } = props;
  const theme = () => player.game().theme;
  const runs = () => props.settled?.runs ?? props.typewriter?.runs ?? [];
  return (
    <View>
      <View accessible accessibilityLabel={plain(runs())} accessibilityLiveRegion={props.typewriter ? "polite" : "none"}>
        <RichText
          runs={runs()}
          typewriter={props.typewriter}
          size={theme().dialogue_font_size}
          lineHeight={theme().line_height}
          color="text-dialogue-foreground"
          end={props.typewriter ? <EndMark player={player} size={theme().dialogue_font_size} /> : null}
        />
      </View>
      <Subtitle runs={props.subtitle ?? props.settled?.subtitle} size={theme().dialogue_font_size} />
    </View>
  );
}

interface Shown {
  key: unknown;
  speaker: Speaker | null;
  line: () => JSX.Element;
}

/** What the box shows: the line being written, or the one a menu answers. */
function current(player: Player): Shown | null {
  const view = player.view();
  if (view === null) return null;
  const { beat } = view;
  const typewriter = player.line();
  if (beat.type === "line" && typewriter !== null) {
    return { key: typewriter, speaker: beat.speaker, line: () => <Line player={player} typewriter={typewriter} subtitle={beat.subtitle} /> };
  }
  if (beat.type === "choice" && beat.prompt !== null) {
    const { prompt } = beat;
    return { key: beat, speaker: prompt.speaker, line: () => <Line player={player} settled={prompt} /> };
  }
  return null;
}

export interface DialogueBoxProps {
  player: Player;
  rehearsal?: boolean;
  /** Hears how much of the foot of the stage it takes. */
  onHeight?: (height: number) => void;
}

/** The dialogue box at the foot of the stage. */
export function DialogueBox(props: DialogueBoxProps) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  // The words stay while the box goes away.
  let last: Shown | null = null;
  const shown = computed(() => (last = current(player) ?? last));
  const lines = () => (frame().compact ? 5 : 3);
  const height = () => player.game().theme.dialogue_font_size * player.game().theme.line_height * lines();
  return (
    <View
      onLayout={({ bounds }) => props.onHeight?.(bounds.size.height)}
      class="absolute inset-x-0 bottom-0 items-center"
      style={{ pointerEvents: "box-none", paddingHorizontal: frame().compact ? 12 : 60, paddingBottom: frame().compact ? Math.max(12, insets().bottom) : 20 }}
    >
      <View class="w-full max-w-290" style={{ pointerEvents: "box-none" }}>
        <View class="pointer-events-none z-1 h-11 justify-end px-6">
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
            style={{ minHeight: height() + 44, paddingTop: 30, paddingBottom: 14, paddingHorizontal: frame().compact ? 24 : 44 }}
          >
            <Each of={shown() ? [shown()!] : []} key={(item) => item.key}>
              {(item) => item().line()}
            </Each>
          </View>
          <QuickBar player={player} drawn={props.rehearsal} />
        </View>
      </View>
    </View>
  );
}

/** The full-screen page of `@mode nvl`: earlier lines stay above the current one. */
export function DialoguePage(props: { player: Player; rehearsal?: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  const page = () => player.view()?.page ?? [];
  const typewriter = () => player.line();
  // The page ends with the current line, which the typewriter writes.
  const settled = () => (typewriter() ? page().slice(0, -1) : page());
  const beat = () => player.view()?.beat;
  const speaker = (line: PageLine) => (
    <If when={line.speaker}>{(who) => <Text class="pb-0.5 text-base font-semibold text-dialogue-muted">{who().name}</Text>}</If>
  );
  return (
    <View
      class="absolute inset-0 justify-end bg-dialogue"
      style={{ pointerEvents: "box-none", backdropFilter: blur(player), paddingHorizontal: frame().compact ? 24 : 120, paddingTop: 48, paddingBottom: 16 }}
    >
      {/* The newest line is always in sight; what no longer fits leaves at the top. */}
      <View class="flex-1 justify-end overflow-hidden" style={{ pointerEvents: "box-none" }}>
        <View class="gap-4 pb-6" style={{ pointerEvents: "box-none", minHeight: "100%" }}>
          <Each of={settled()} key="index">
            {(line) => (
              <View class="pointer-events-none">
                {speaker(line())}
                <Line player={player} settled={line()} />
              </View>
            )}
          </Each>
          <Each of={typewriter() ? [typewriter()!] : []} key={(item) => item}>
            {(item) => (
              <View class="pointer-events-none">
                {speaker(page().at(-1) ?? { speaker: null, runs: [] })}
                <Line player={player} typewriter={item()} subtitle={page().at(-1)?.subtitle} />
              </View>
            )}
          </Each>
          <If when={beat()?.type === "choice"}>
            <Choices player={player} inline rehearsal={props.rehearsal} />
          </If>
        </View>
      </View>
      <QuickBar player={player} drawn={props.rehearsal} />
    </View>
  );
}
