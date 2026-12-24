import { type AnimatedNode, createMotion, Image, type JSX, reduceMotion, type Size, Text, View } from "nsh";

import { headingFont } from "../fonts";
import { rightToLeft } from "../language";
import { OwnPart, partProps, titleActions } from "../parts";
import type { Player } from "../player";
import { motion } from "../theme";
import { Button, FrameContext, InterfaceFrame, useInsets } from "../ui";

const APART_MS = 60;

function Rise(props: { order: number; class?: string; children: JSX.Element }) {
  const moves = createMotion({
    enter: reduceMotion() ? "fadeIn" : { keyframes: { opacity: [0, 1], translateY: [12, 0] }, easing: "easeOut" },
    duration: motion.slow,
    delay: reduceMotion() ? 0 : props.order * APART_MS,
    ignoreReduceMotion: true,
  });
  return (
    <View class={props.class} style={{ opacity: moves.opacity as AnimatedNode, transform: moves.transform }}>
      {props.children}
    </View>
  );
}

/** The picture under the title screen, over the whole window. */
export function TitleBackdrop(props: { player: Player }) {
  const { player } = props;
  return (
    <View class="absolute inset-0 bg-stage">
      <If
        when={player.game().title_image}
        else={
          <View class="flex-1 bg-linear-to-br from-stage to-primary/35" />
        }
      >
        {(image) => <Image src={player.url(image())} class="absolute inset-0 object-cover" />}
      </If>
      <View class={`absolute inset-0 ${rightToLeft() ? "bg-linear-to-l" : "bg-linear-to-r"} from-stage/85 via-stage/35 to-transparent`} />
    </View>
  );
}

/** The first screen, in the game's own way if it has one. */
export function TitleScreen(props: { player: Player; size: Size }) {
  const { player } = props;
  const builtIn = () => (
    <>
      <TitleBackdrop player={player} />
      <InterfaceFrame rect={{ x: 0, y: 0, ...props.size }}>
        <Title player={player} />
      </InterfaceFrame>
    </>
  );
  if (player.custom.title === null) return builtIn();
  return (
    <OwnPart player={player} part="title" fallback={builtIn}>
      <InterfaceFrame rect={{ x: 0, y: 0, ...props.size }}>
        <OwnTitle player={player} />
      </InterfaceFrame>
    </OwnPart>
  );
}

function OwnTitle(props: { player: Player }) {
  const { player } = props;
  const Own = player.custom.title!;
  const own = partProps(player, FrameContext());
  const { title_image, version } = player.game();
  return (
    <Own
      {...own}
      title={() => player.game().title}
      version={version}
      picture={title_image === null ? null : player.url(title_image)}
      actions={() => titleActions(player)}
    />
  );
}

export interface TitlePictureProps {
  player: Player;
  /** The room there is, in points. */
  width: number;
  height: number;
}

/** The title screen as a picture, for whoever makes the game: nothing on it answers. */
export function TitlePicture(props: TitlePictureProps) {
  const { player } = props;
  return (
    <View class="pointer-events-none absolute inset-0 overflow-hidden" accessibilityElementsHidden>
      <TitleBackdrop player={player} />
      <InterfaceFrame picture rect={{ x: 0, y: 0, width: props.width, height: props.height }}>
        <Title player={player} />
      </InterfaceFrame>
    </View>
  );
}

/** The first screen of a game. */
export function Title(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  const aside = () => (frame().compact ? 28 : 72);
  return (
    <View
      class="flex-1 justify-between"
      style={{
        paddingLeft: rightToLeft() ? 28 : Math.max(aside(), insets().left + 28),
        paddingRight: rightToLeft() ? Math.max(aside(), insets().right + 28) : 28,
        paddingTop: Math.max(72, insets().top + 28),
        paddingBottom: Math.max(56, insets().bottom + 28),
      }}
    >
      <Rise order={0}>
        <Text role="header" class={`text-pretty font-bold text-stage-foreground ${frame().compact ? "text-5xl leading-tight" : "text-6xl leading-tight"}`} style={{ maxWidth: 760, fontFamily: headingFont(player) }}>
          {player.game().title}
        </Text>
      </Rise>
      <Rise order={1} class="w-64 gap-1">
        <Each of={titleActions(player)} key={(action) => action.id}>
          {(action, index) => (
            <Button variant={index() === 0 ? "primary" : "stage"} size="lg" align="start" onPress={() => action().run()}>
              {action().label}
            </Button>
          )}
        </Each>
      </Rise>
    </View>
  );
}
