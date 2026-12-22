import { type AnimatedNode, createMotion, keymap, platform, reduceMotion, signal, Text, View, type ViewRef } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import type { Player } from "../player";
import type { ChoiceBeat, OptionView } from "../runtime/protocol";
import { plain } from "../text";
import { motion } from "../theme";
import { Icon } from "../ui";
import { blur } from "./Dialogue";
import { RichText } from "./RichText";
import { Subtitle } from "./Subtitle";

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
  const theme = () => player.game().theme;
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
        class={`group min-h-14 flex-row items-center gap-4 rounded-(--radius) border border-dialogue-border bg-dialogue px-5 py-3 shadow-md transition duration-200 hover:border-primary active:scale-98 focus-visible:border-primary focus-visible:outline-2 focus-visible:outline-ring motion-reduce:active:scale-100 ${props.passed ? "opacity-0" : ""}`}
        style={{ backdropFilter: blur(player) }}
      >
        <Text class="w-4 text-center text-sm text-dialogue-muted tabular-nums group-hover:text-primary">
          {platform.desktop && props.position < 9 ? props.position + 1 : ""}
        </Text>
        <View class={`flex-1 gap-0.5 ${option.enabled ? "" : "opacity-55"}`}>
          <RichText
            runs={option.runs}
            size={theme().dialogue_font_size * 0.92}
            lineHeight={1.4}
            color="text-dialogue-foreground"
            class="text-center"
          />
          <Subtitle runs={option.subtitle} size={theme().dialogue_font_size * 0.92} class="text-center" />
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

/** The options of a menu. */
export function Choices(props: ChoicesProps) {
  const { player } = props;
  const beat = () => {
    const beat = player.view()?.beat;
    return beat?.type === "choice" ? beat : null;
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
    const covered = () => player.page() !== null || player.question() !== null || player.hidden();
    const step = (by: number) => {
      if (covered()) return;
      const open = choice.options.flatMap((option, at) => (option.enabled ? [at] : []));
      const at = open.indexOf(focused);
      const to = at < 0 ? (by > 0 ? 0 : open.length - 1) : (at + by + open.length) % open.length;
      focused = open[to] ?? -1;
      buttons.get(focused)?.focus();
    };
    if (!props.rehearsal) {
      const options = { scope: "window", when: "notEditing" } as const;
      keymap.bind({ down: () => step(1), up: () => step(-1) }, options);
      choice.options.slice(0, 9).forEach((option, at) => {
        keymap.bind(String(at + 1), () => !covered() && choose(option), options);
      });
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
      class={props.inline ? "" : "absolute inset-x-0 top-0 justify-center px-6"}
      style={props.inline ? { pointerEvents: "box-none" } : { pointerEvents: "box-none", bottom: beat()?.prompt ? 260 : 0 }}
    >
      <Each of={beat() ? [beat()!] : []} key={(choice) => choice}>
        {(choice) => menu(choice())}
      </Each>
    </View>
  );
}
