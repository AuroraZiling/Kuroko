import { type AnimatedNode, createMotion, keymap, platform, reduceMotion, signal, Text, View, type ViewRef } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import { OwnPart, partProps } from "../parts";
import type { Player } from "../player";
import type { ChoiceOption, WordsStyle } from "../runtime/game-ui";
import type { ChoiceBeat, OptionView } from "../runtime/protocol";
import { plain } from "../text";
import { motion } from "../theme";
import { FrameContext, Icon } from "../ui";
import { BoxPicture, edgeOf } from "./BoxPicture";
import { blur, boxHeight, placeOf } from "./Dialogue";
import { RichText } from "./RichText";
import { Subtitle } from "./Subtitle";

/** The words of an option, with the second language under them. */
function OptionWords(props: { player: Player; option: OptionView; style?: WordsStyle; centered?: boolean }) {
  const size = () => props.style?.size ?? props.player.game().theme.dialogue_font_size * 0.92;
  const place = () => (props.centered ? "text-center" : "");
  return (
    <>
      <RichText
        runs={props.option.runs}
        size={size()}
        lineHeight={props.style?.lineHeight ?? 1.4}
        color={props.style?.color ?? "text-dialogue-foreground"}
        class={place()}
      />
      <Subtitle runs={props.option.subtitle} size={size()} color={props.style?.color} class={place()} />
    </>
  );
}

interface OptionProps {
  player: Player;
  option: OptionView;
  position: number;
  /** Another option was chosen. */
  passed: boolean;
  onChoose: () => void;
  onReady: (button: ViewRef) => void;
}

function Option(props: OptionProps) {
  const { player, option } = props;
  const picture = () => player.game().theme.boxes.choice;
  const look = () =>
    picture()
      ? "hover:scale-102 motion-reduce:hover:scale-100"
      : "rounded-(--radius) border border-dialogue-border bg-dialogue shadow-md hover:border-primary focus-visible:border-primary";
  const moves = createMotion({
    enter: reduceMotion() ? "fadeIn" : { keyframes: { opacity: [0, 1], translateY: [16, 0] }, spring: motion.settle },
    delay: reduceMotion() ? 0 : props.position * motion.stagger,
    ignoreReduceMotion: true,
  });
  return (
    <View style={{ opacity: moves.opacity as AnimatedNode, transform: moves.transform }}>
      <Button
        ref={props.onReady}
        accessibilityLabel={option.hint ? `${plain(option.runs)}. ${option.hint}` : plain(option.runs)}
        disabled={!option.enabled}
        onPress={props.onChoose}
        class={`group min-h-14 flex-row items-center gap-4 py-3 transition duration-200 active:scale-98 focus-visible:outline-2 focus-visible:outline-ring motion-reduce:active:scale-100 ${look()} ${props.passed ? "opacity-0" : ""}`}
        style={{ backdropFilter: picture() ? "none" : blur(player), paddingHorizontal: Math.max(20, edgeOf(picture()) + 8) }}
      >
        <If when={picture()}>{(box) => <BoxPicture player={player} box={box()} />}</If>
        <Text class="w-4 text-center text-sm text-dialogue-muted tabular-nums group-hover:text-primary">
          {platform.desktop && props.position < 9 ? props.position + 1 : ""}
        </Text>
        <View class={`flex-1 gap-0.5 ${option.enabled ? "" : "opacity-55"}`}>
          <OptionWords player={player} option={option} centered />
          <If when={option.hint}>{(hint) => <Text class="text-center text-sm text-dialogue-foreground">{hint()}</Text>}</If>
        </View>
        <View class="w-4 items-center">
          <If when={!option.enabled}>
            <Icon name="lock" size="sm" class="tint-dialogue-muted" />
          </If>
        </View>
      </Button>
    </View>
  );
}

export interface ChoicesProps {
  player: Player;
  /** Under the text of a full-screen page. */
  inline?: boolean;
  /** The window's keys are not the game's: the options are reached with Tab. */
  rehearsal?: boolean;
}

/** The menu the story waits at. */
const menuOf = (player: Player) => {
  const beat = player.view()?.beat;
  return beat?.type === "choice" ? beat : null;
};

/** What lies over the story takes the keys. */
const covered = (player: Player) => player.page() !== null || player.question() !== null || player.hidden();

/** Has the keys 1 to 9 choose from `options`. */
function bindNumbers(player: Player, options: readonly OptionView[], choose: (option: OptionView) => void): void {
  options.slice(0, 9).forEach((option, at) => {
    keymap.bind(String(at + 1), () => !covered(player) && choose(option), { scope: "window", when: "notEditing" });
  });
}

/** The options of a menu, in the game's own way if it has one. */
export function Choices(props: ChoicesProps) {
  const { player } = props;
  const Own = player.custom.choices;
  if (Own === null) return <Options {...props} />;
  const own = partProps(player, FrameContext());
  const list = (choice: ChoiceBeat) => {
    const choose = (option: OptionView) => {
      if (option.enabled && menuOf(player) === choice) player.choose(option.index);
    };
    bindNumbers(player, choice.options, choose);
    const options = choice.options.map(
      (option): ChoiceOption => ({
        text: plain(option.runs),
        words: (style) => <OptionWords player={player} option={option} style={style} />,
        enabled: option.enabled,
        hint: option.hint,
        choose: () => choose(option),
      }),
    );
    return <Own {...own} options={options} />;
  };
  return (
    <OwnPart player={player} part="choices" fallback={() => <Options {...props} inline={false} />}>
      <Each of={menuOf(player) ? [menuOf(player)!] : []} key={(choice) => choice}>
        {(choice) => list(choice())}
      </Each>
    </OwnPart>
  );
}

/** The player's own list of options. */
function Options(props: ChoicesProps) {
  const { player } = props;
  const frame = FrameContext();
  const beat = () => menuOf(player);
  // The room of what the menu answers stays free.
  const room = () => {
    const taken = beat()?.prompt ? boxHeight(player) : 0;
    return placeOf(player, frame().compact) === "bottom" ? { top: 0, bottom: taken } : { top: taken, bottom: 0 };
  };
  const menu = (choice: ChoiceBeat) => {
    const chosen = signal<number | null>(null);
    const choose = (option: OptionView) => {
      if (chosen() !== null || !option.enabled) return;
      chosen.set(option.index);
      // The chosen option stays a moment while the others leave.
      setTimeout(() => beat() === choice && player.choose(option.index), motion.base);
    };

    const buttons = new Map<number, ViewRef>();
    let focused = -1;
    const step = (by: number) => {
      if (covered(player)) return;
      const open = choice.options.flatMap((option, at) => (option.enabled ? [at] : []));
      const at = open.indexOf(focused);
      const to = at < 0 ? (by > 0 ? 0 : open.length - 1) : (at + by + open.length) % open.length;
      focused = open[to] ?? -1;
      buttons.get(focused)?.focus();
    };
    if (!props.rehearsal) {
      const options = { scope: "window", when: "notEditing" } as const;
      keymap.bind({ down: () => step(1), up: () => step(-1) }, options);
      bindNumbers(player, choice.options, choose);
    }
    return (
      <View
        role="group"
        accessibilityLabel={t("story.choices")}
        class="w-full max-w-160 gap-3 self-center"
        style={{ pointerEvents: chosen() === null ? "box-none" : "none" }}
      >
        <Each of={choice.options} key={(option) => option.index}>
          {(option, position) => (
            <Option
              player={player}
              option={option()}
              position={position()}
              passed={chosen() !== null && chosen() !== option().index}
              onChoose={() => choose(option())}
              onReady={(button) => buttons.set(position(), button)}
            />
          )}
        </Each>
      </View>
    );
  };
  return (
    <View
      class={props.inline ? "" : "absolute inset-x-0 justify-center px-6"}
      style={props.inline ? { pointerEvents: "box-none" } : { pointerEvents: "box-none", ...room() }}
    >
      <Each of={beat() ? [beat()!] : []} key={(choice) => choice}>
        {(choice) => menu(choice())}
      </Each>
    </View>
  );
}
