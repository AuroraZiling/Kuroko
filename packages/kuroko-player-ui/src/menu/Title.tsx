import { type AnimatedNode, createMotion, Image, type JSX, reduceMotion, Text, View } from "nsh";
import { t } from "nsh/i18n";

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
      <View class="absolute inset-0 bg-linear-to-r from-stage/85 via-stage/35 to-transparent" />
    </View>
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
  const newest = () => player.newestSave;
  return (
    <View
      class="flex-1 justify-between"
      style={{
        paddingLeft: Math.max(frame().compact ? 28 : 72, insets().left + 28),
        paddingRight: 28,
        paddingTop: Math.max(72, insets().top + 28),
        paddingBottom: Math.max(56, insets().bottom + 28),
      }}
    >
      <Rise order={0}>
        <Text role="header" class={`text-pretty font-bold text-stage-foreground ${frame().compact ? "text-5xl leading-tight" : "text-6xl leading-tight"}`} style={{ maxWidth: 760 }}>
          {player.game().title}
        </Text>
      </Rise>
      <Rise order={1} class="w-64 gap-1">
        <If when={newest()}>
          {(save) => (
            <Button variant="primary" size="lg" align="start" onPress={() => void player.load(save().slot)}>
              {t("title.continue")}
            </Button>
          )}
        </If>
        <Button variant={newest() ? "stage" : "primary"} size="lg" align="start" onPress={() => player.start()}>
          {t("title.start")}
        </Button>
        <Button variant="stage" size="lg" align="start" onPress={() => player.openPage("load")}>
          {t("page.load")}
        </Button>
        <Button variant="stage" size="lg" align="start" onPress={() => player.openPage("settings")}>
          {t("page.settings")}
        </Button>
        <If when={player.game().gallery}>
          <Button variant="stage" size="lg" align="start" onPress={() => player.openPage("gallery")}>
            {t("page.gallery")}
          </Button>
        </If>
      </Rise>
    </View>
  );
}
