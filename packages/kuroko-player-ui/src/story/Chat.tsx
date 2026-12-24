import { type AnimatedNode, createMotion, type JSX, reduceMotion, signal, Text, View } from "nsh";
import { t } from "nsh/i18n";

import { OwnPart, partProps } from "../parts";
import type { Player } from "../player";
import type { ChatMessage, WordsStyle } from "../runtime/game-ui";
import type { PageLine, Speaker } from "../runtime/protocol";
import { plain } from "../text";
import { groundOf, motion, textOn } from "../theme";
import { FrameContext, Icon, useInsets } from "../ui";
import { FOOT, Foot } from "./Bubble";
import { Choices } from "./Choices";
import { draftOf, ends, Line, type Retouch, Room, wordPresses } from "./Dialogue";

/** How wide the phone is, and how far it keeps from the edges of the stage. */
const [WIDTH, EDGE] = [460, 20];
/** The sign of who writes, beside what they write. */
const SIGN = 36;
/** The size of the words, of that in the dialogue box. */
const WORDS = 0.82;
/** How many messages are drawn. Those before them are out of sight, and in the backlog. */
const DRAWN = 30;

interface Message {
  line: PageLine;
  /** Its place on the page. */
  index: number;
  own: boolean;
  /** The one before it is from the same person. */
  goesOn: boolean;
}

const isOwn = (player: Player, speaker: Speaker | null) => {
  const own = player.view()?.own;
  return own !== undefined && speaker !== null && (speaker.id === own || speaker.name === own);
};
const same = (a: Speaker | null | undefined, b: Speaker | null) => a != null && b !== null && a.id === b.id && a.name === b.name;

/** The messages that are drawn. */
function messagesOf(player: Player): Message[] {
  const page = player.view()?.page ?? [];
  const first = Math.max(0, page.length - DRAWN);
  return page.slice(first).map((line, at) => ({
    line,
    index: first + at,
    own: isOwn(player, line.speaker),
    goesOn: same(page[first + at - 1]?.speaker, line.speaker),
  }));
}

/** Everybody who writes, but whose phone it is. */
function others(player: Player): Speaker[] {
  const all = new Map<string, Speaker>();
  for (const { speaker } of player.view()?.page ?? []) {
    if (speaker !== null && !isOwn(player, speaker)) all.set(speaker.id ?? speaker.name, speaker);
  }
  return [...all.values()];
}

/** The words of a message. The newest one is told to screen readers as it comes. */
function MessageWords(props: { player: Player; message: Message; style?: WordsStyle }): JSX.Element {
  const { player } = props;
  const newest = () => props.message.index === (player.view()?.page.length ?? 0) - 1;
  const style = (): WordsStyle => ({ size: player.game().theme.dialogue_font_size * WORDS, lineHeight: 1.4, mark: false, ...props.style });
  const read = () => player.readOnPage(props.message.index);
  return (
    <If when={newest() ? player.line() : null} else={<Line player={player} settled={props.message.line} read={read()} style={style()} />}>
      {(line) => <Line player={player} typewriter={line()} subtitle={props.message.line.subtitle} read={read()} style={style()} />}
    </If>
  );
}

/** A conversation on a phone: `@mode chat`. */
export function ChatPage(props: { player: Player; rehearsal?: boolean; retouch?: Retouch }) {
  const { player } = props;
  const builtIn = () => <Phone {...props} />;
  if (player.custom.chat === null) return builtIn();
  const Own = player.custom.chat;
  const messages = (): ChatMessage[] =>
    messagesOf(player).map((message) => ({
      speaker: message.line.speaker,
      own: message.own,
      text: plain(message.line.runs),
      words: (style) => <MessageWords player={player} message={message} style={style} />,
    }));
  return (
    <View class="absolute inset-0" style={{ pointerEvents: "box-none" }}>
      <OwnPart player={player} part="chat" fallback={builtIn}>
        <Own
          {...partProps(player, FrameContext())}
          messages={messages}
          others={() => others(player)}
          finished={() => ends(player)}
          opacity={() => player.preferences().box_opacity}
        />
      </OwnPart>
      <Foot player={player} drawn={props.rehearsal} />
    </View>
  );
}

function Phone(props: { player: Player; rehearsal?: boolean; retouch?: Retouch }) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  const look = () => groundOf(player.game().theme, player.preferences().box_opacity);
  const width = () => (frame().compact ? frame().width - 2 * Math.max(12, insets().left) : WIDTH);
  const replies = () => player.view()?.beat.type === "choice" && player.custom.choices === null;
  return (
    <View class="absolute inset-0" style={{ pointerEvents: "box-none" }}>
      <View class="flex-1 items-center" style={{ pointerEvents: "box-none", paddingTop: Math.max(EDGE, insets().top), paddingBottom: FOOT }}>
        <View testID="chat" class="flex-1 overflow-hidden rounded-(--radius-lg) border shadow-lg" style={{ ...look(), pointerEvents: "box-none", width: width() }}>
          <Head player={player} />
          {/* The newest message is always in sight; what no longer fits leaves at the top. */}
          <View class="flex-1 justify-end overflow-hidden px-4" style={{ pointerEvents: "box-none" }}>
            <View class="pt-4" style={{ pointerEvents: "box-none", minHeight: "100%" }}>
              <Each of={messagesOf(player)} key={(message) => message.index}>
                {(message) => <MessageView {...props} message={message()} />}
              </Each>
              <If when={replies()}>
                <View class="pt-4" style={{ pointerEvents: "box-none" }}>
                  <Choices player={player} inline rehearsal={props.rehearsal} />
                </View>
              </If>
              <Waiting player={player} />
            </View>
          </View>
        </View>
      </View>
      <Foot player={player} drawn={props.rehearsal} />
    </View>
  );
}

/** Who the messages are exchanged with. */
function Head(props: { player: Player }) {
  const names = () => others(props.player).map(({ name }) => name);
  return (
    <View class="pointer-events-none h-13 items-center justify-center border-b border-dialogue-border px-4">
      <Text role="header" class="text-base font-semibold text-dialogue-foreground" style={{ numberOfLines: 1 }}>
        {names().length > 0 ? names().join(", ") : t("story.messages")}
      </Text>
    </View>
  );
}

/** Says that a press goes on, under the newest message. It keeps its place while hidden. */
function Waiting(props: { player: Player }) {
  return (
    <View class="h-8 items-center justify-center" accessibilityElementsHidden style={{ visibility: ends(props.player) ? "visible" : "hidden" }}>
      <View class="animate-bounce motion-reduce:animate-none" style={{ animationDuration: 1600 }}>
        <Icon name="more" class="tint-dialogue-muted" />
      </View>
    </View>
  );
}

function MessageView(props: { player: Player; message: Message; rehearsal?: boolean; retouch?: Retouch }) {
  const { player } = props;
  const { message } = props;
  const { own, goesOn, line } = message;
  const newest = () => message.index === (player.view()?.page.length ?? 0) - 1;
  const moves = createMotion({
    enter: reduceMotion() ? "fadeIn" : { keyframes: { opacity: [0, 1], translateY: [10, 0] }, easing: "easeOut" },
    duration: motion.base,
    ignoreReduceMotion: true,
  });
  const typed = () => newest() && draftOf(props.retouch) !== null;
  const words = (style?: WordsStyle) => (
    <View style={{ pointerEvents: wordPresses(player, props.rehearsal) }}>
      <If when={!typed()} else={<Room player={player} draft={draftOf(props.retouch) ?? ""} />}>
        <MessageWords player={player} message={message} style={style} />
      </If>
      <If when={newest() ? props.retouch : undefined}>
        {(retouch) => (
          <View class="absolute -inset-3" style={{ pointerEvents: "box-none" }}>
            {retouch().over(() => ({ top: 12, left: 12, right: 12, bottom: 12 }))}
          </View>
        )}
      </If>
    </View>
  );
  const motionStyle = { opacity: moves.opacity as AnimatedNode, transform: moves.transform };
  const { speaker } = line;
  if (speaker === null) {
    // A date, or what somebody sees who holds the phone.
    return (
      <View class="self-center px-6 pt-4" style={{ ...motionStyle, pointerEvents: "box-none" }}>
        {words({ size: player.game().theme.dialogue_font_size * 0.68, color: "text-dialogue-muted" })}
      </View>
    );
  }
  return (
    <View
      class={`flex-row gap-2 ${own ? "justify-end ps-12" : "pe-12"} ${goesOn ? "pt-1" : "pt-4"}`}
      style={{ ...motionStyle, pointerEvents: "box-none" }}
    >
      {!own && (
        <View class="pointer-events-none" style={{ width: SIGN }}>
          {!goesOn && <Sign speaker={speaker} />}
        </View>
      )}
      <View class={`shrink gap-1 ${own ? "items-end" : "items-start"}`} style={{ pointerEvents: "box-none" }}>
        {!own && !goesOn && <Text class="pointer-events-none text-sm text-dialogue-muted">{speaker.name}</Text>}
        <View
          class={`rounded-(--radius) px-3.5 py-2 ${own ? "bg-primary" : "bg-dialogue-foreground/12"}`}
          style={{ pointerEvents: "box-none" }}
        >
          {words(own ? { color: "text-primary-foreground" } : undefined)}
        </View>
      </View>
    </View>
  );
}

/** The first letter of a name, in the color of who has it. */
function Sign(props: { speaker: Speaker }) {
  const { name, color } = props.speaker;
  return (
    <View
      accessibilityElementsHidden
      class={`items-center justify-center rounded-full ${color === null ? "bg-dialogue-foreground/20" : ""}`}
      style={{ width: SIGN, height: SIGN, ...(color === null ? {} : { backgroundColor: color }) }}
    >
      <Text class="text-base font-semibold text-dialogue-foreground" style={color === null ? {} : { color: textOn(color) }}>
        {[...name][0]?.toUpperCase() ?? ""}
      </Text>
    </View>
  );
}
