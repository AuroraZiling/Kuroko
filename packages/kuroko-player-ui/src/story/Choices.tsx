import { type AnimatedNode, createMotion, keymap, platform, reduceMotion, Scroll, signal, Text, View, type ViewRef } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import { ArrangeContext, beside, layAt, type Spot, spanOf, spotOf } from "../layout";
import { OwnPart, partProps } from "../parts";
import type { Player } from "../player";
import type { ChoiceOption, WordsStyle } from "../runtime/game-ui";
import type { ChoiceBeat, OptionView } from "../runtime/protocol";
import { plain } from "../text";
import { motion } from "../theme";
import { FrameContext, Icon, useControl } from "../ui";
import { BoxPicture, edgeOf } from "./BoxPicture";
import { Countdown } from "./Countdown";
import { blur, boxHeight, boxSpot } from "./Dialogue";
import { plainLook } from "./look";
import { RichText } from "./RichText";
import { Subtitle } from "./Subtitle";

/** The words of an option, with the second language under them. */
function OptionWords(props: { player: Player; option: OptionView; style?: WordsStyle; centered?: boolean }) {
  const size = () => (props.style?.size ?? props.player.game().theme.dialogue_font_size * 0.92) * props.player.textScale;
  const place = () => (props.centered ? "text-center" : "");
  const look = () => plainLook(props.player);
  return (
    <>
      <RichText
        runs={props.option.runs}
        size={size()}
        lineHeight={props.style?.lineHeight ?? 1.4}
        color={props.style?.color ?? (props.option.chosen && props.player.game().theme.read_text !== null ? "text-dialogue-read" : "text-choice-foreground")}
        class={place()}
        look={look()}
      />
      <Subtitle runs={props.option.subtitle} size={size()} color={props.style?.color} class={place()} look={look()} />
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
      : "rounded-(--radius) border border-dialogue-border bg-choice shadow-md hover:border-primary focus-visible:border-primary";
  const label = option.hint ? `${plain(option.runs)}. ${option.hint}` : plain(option.runs);
  const { moved, press, ring } = useControl(() => props.onChoose(), {
    silent: true,
    leads: true,
    label: () => label,
    language: () => player.game().language,
    enabled: () => option.enabled && !props.passed,
    ref: props.onReady,
  });
  /** What the color of a theme says without words. */
  const chosen = () => option.chosen && player.game().theme.read_text !== null;
  const moves = createMotion({
    enter: reduceMotion() ? "fadeIn" : { keyframes: { opacity: [0, 1], translateY: [16, 0] }, spring: motion.settle },
    delay: reduceMotion() ? 0 : props.position * motion.stagger,
    ignoreReduceMotion: true,
  });
  return (
    <View style={{ opacity: moves.opacity as AnimatedNode, transform: moves.transform }}>
      <Button
        {...moved}
        accessibilityLabel={label}
        accessibilityDescription={chosen() ? t("story.chosen") : undefined}
        disabled={!option.enabled}
        onPress={press}
        class={`group min-h-14 flex-row items-center gap-4 py-3 transition duration-200 active:scale-98 focus-visible:outline-2 focus-visible:outline-ring motion-reduce:active:scale-100 ${look()} ${ring()} ${props.passed ? "opacity-0" : ""}`}
        style={{ backdropFilter: picture() ? "none" : blur(player), paddingHorizontal: Math.max(20, edgeOf(picture()) + 8) }}
      >
        <If when={picture()}>{(box) => <BoxPicture player={player} box={box()} />}</If>
        <Text class="w-4 text-center text-sm text-choice-foreground/65 tabular-nums group-hover:text-primary">
          {platform.desktop && props.position < 9 ? props.position + 1 : ""}
        </Text>
        <View class={`flex-1 gap-0.5 ${option.enabled ? "" : "opacity-55"}`}>
          <OptionWords player={player} option={option} centered />
          <If when={option.hint}>{(hint) => <Text class="text-center text-sm text-choice-foreground">{hint()}</Text>}</If>
        </View>
        <View class="w-4 items-center">
          <If when={!option.enabled}>
            <Icon name="lock" size="sm" class="tint-choice-foreground/65" />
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
  /** How much of the stage the dialogue box takes, or what is told between bubbles, as it was measured. */
  taken?: number;
}

/** What the quick actions take at the foot of the stage where there is no box. */
const LOW = 72;

/** The menu the story waits at. */
const menuOf = (player: Player) => {
  const beat = player.view()?.beat;
  return beat?.type === "choice" ? beat : null;
};

/** What lies over the story takes the keys. */
const covered = (player: Player) => player.covered() || player.hidden();

/** Has the keys 1 to 9 choose from `options`. */
function bindNumbers(player: Player, options: readonly OptionView[], choose: (option: OptionView) => void): void {
  options.slice(0, 9).forEach((option, at) => {
    keymap.bind(String(at + 1), () => !covered(player) && choose(option), { when: "notEditing" });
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
      if (!option.enabled || menuOf(player) !== choice) return;
      player.sound("press");
      player.choose(option.index);
    };
    bindNumbers(player, choice.options, choose);
    const options = choice.options.map(
      (option): ChoiceOption => ({
        text: plain(option.runs),
        words: (style) => <OptionWords player={player} option={option} style={style} />,
        enabled: option.enabled,
        hint: option.hint,
        chosen: option.chosen,
        fallback: option.index === choice.limit?.default,
        choose: () => choose(option),
      }),
    );
    return <Own {...own} options={options} time={() => player.time()} />;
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
  /** No box is under them: they stand at the foot of the stage, away from the faces. */
  const low = () => {
    const mode = player.view()?.mode;
    return mode === "bubble" || mode === "chat";
  };
  // The room of what the menu answers stays free.
  const room = () => {
    if (low()) {
      const told = beat()?.prompt && player.view()?.mode === "bubble" ? (props.taken ?? 0) : 0;
      return { top: 0, bottom: LOW + (told > 0 ? told + 4 : 0) };
    }
    const taken = beat()?.prompt ? Math.max(boxHeight(player, frame()), props.taken ?? 0) : 0;
    const box = boxSpot(player, frame());
    // Beside the box all of the height is theirs.
    if (beside(spanOf(box, frame().width), spanOf(across(), frame().width))) return { top: 0, bottom: 0 };
    return box.y === "end" ? { top: 0, bottom: taken } : { top: taken, bottom: 0 };
  };
  const across = () => spotOf(player.game().theme, "choices", frame(), frame());
  /** Where they are in the room there is. */
  const spot = (): Spot => {
    const { top, bottom } = room();
    const spot = spotOf(player.game().theme, "choices", frame(), { width: frame().width, height: frame().height - top - bottom });
    return low() && player.game().theme.layout.choices === undefined ? { ...spot, y: "end", dy: 0 } : spot;
  };
  const arrange = ArrangeContext();
  const free = () => ({ width: frame().width, height: frame().height - room().top - room().bottom });
  const menu = (choice: ChoiceBeat) => {
    const picked = signal<number | null>(null);
    /** What the player chose, or what is taken as their time is over. */
    const chosen = () => picked() ?? player.fallback();
    const choose = (option: OptionView) => {
      if (chosen() !== null || !option.enabled) return;
      picked.set(option.index);
      player.decided();
      player.sound("press");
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
      const button = buttons.get(focused);
      button?.focus();
      button?.reveal({ vertical: "nearest" });
    };
    if (!props.rehearsal) {
      const options = { when: "notEditing" } as const;
      keymap.bind({ down: () => step(1), up: () => step(-1) }, options);
      bindNumbers(player, choice.options, choose);
    }
    return (
      <View
        role="group"
        accessibilityLabel={t("story.choices")}
        class={`gap-3 ${props.inline ? "w-full max-w-160 self-center" : ""}`}
        style={{ pointerEvents: chosen() === null ? "box-none" : "none", ...(props.inline ? {} : { width: spot().width }) }}
      >
        <If when={player.time()}>{(time) => <Countdown time={time()} />}</If>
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
        {!props.inline && arrange?.over("choices", free)}
      </View>
    );
  };
  const menus = () => (
    <Each of={beat() ? [beat()!] : []} key={(choice) => choice}>
      {(choice) => menu(choice())}
    </Each>
  );
  if (props.inline) return <View style={{ pointerEvents: "box-none" }}>{menus()}</View>;
  // Many options, or large ones, scroll.
  const [height, whole] = [signal(0), signal(0)];
  const over = () => whole() - height() > 1;
  return (
    <Scroll
      class="absolute inset-x-0"
      style={{ pointerEvents: over() ? "auto" : "box-none", ...room() }}
      scrollable={over()}
      bounces={false}
      contentClass="grow"
      contentStyle={{ pointerEvents: "box-none", ...layAt(spot()) }}
      onLayout={({ bounds }) => height.set(bounds.size.height)}
    >
      <View style={{ pointerEvents: "box-none", paddingVertical: over() ? 16 : 0 }} onLayout={({ bounds }) => whole.set(bounds.size.height)}>
        {menus()}
      </View>
    </Scroll>
  );
}
