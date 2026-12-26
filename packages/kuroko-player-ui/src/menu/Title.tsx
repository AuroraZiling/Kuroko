import { type AnimatedNode, createMotion, Image, type JSX, reduceMotion, signal, type Size, Text, View } from "nsh";

import { headingFont } from "../fonts";
import { rightToLeft } from "../language";
import { ArrangeContext, beside, layAt, type Side, spanOf, spotOf } from "../layout";
import { OwnPart, partProps, titleActions } from "../parts";
import type { Player } from "../player";
import { BoxPicture, edgeOf } from "../story/BoxPicture";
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

const SHADES: Readonly<Record<Side, string>> = {
  start: "bg-linear-to-r from-stage/85 via-stage/35 to-transparent",
  center: "bg-linear-to-t from-stage/75 via-stage/25 to-stage/35",
  end: "bg-linear-to-l from-stage/85 via-stage/35 to-transparent",
};

/** The picture under the title screen, over the whole window. It is darker where the words are. */
export function TitleBackdrop(props: { player: Player; image?: string }) {
  const { player } = props;
  const image = () => {
    const own = player.game().title_image;
    return props.image ?? (own === null ? null : player.url(own));
  };
  const shade = () => {
    const room = { width: 1280, height: 720, compact: false };
    const [title, menu] = (["title", "title_menu"] as const).map((part) => spotOf(player.game().theme, part, room, room).x);
    return SHADES[title === menu ? title! : "center"];
  };
  return (
    <View class="absolute inset-0 bg-stage">
      <If
        when={image()}
        else={
          <View class="flex-1 bg-linear-to-br from-stage to-primary/35" />
        }
      >
        {(url) => <Image src={url()} class="absolute inset-0 object-cover" />}
      </If>
      <View class={`absolute inset-0 ${shade()}`} />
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
  /** Where to load another picture from, to see how the words look on it. */
  image?: string;
}

/** The title screen as a picture, for whoever makes the game: nothing on it answers but what they arrange it with. */
export function TitlePicture(props: TitlePictureProps) {
  const { player } = props;
  const arrange = ArrangeContext();
  return (
    <View class={`absolute inset-0 overflow-hidden ${arrange === null ? "pointer-events-none" : ""}`} accessibilityElementsHidden={arrange === null}>
      <TitleBackdrop player={player} image={props.image} />
      <InterfaceFrame picture open={arrange !== null} rect={{ x: 0, y: 0, width: props.width, height: props.height }}>
        <Title player={player} />
      </InterfaceFrame>
    </View>
  );
}

/** The game's name, or its logo. */
function Name(props: { player: Player; width?: number; at?: Side }) {
  const { player } = props;
  const frame = FrameContext();
  const theme = () => player.game().theme;
  const size = () => {
    const own = theme().title_font_size;
    return own === null ? {} : { fontSize: frame().compact ? own * 0.8 : own, lineHeight: (frame().compact ? own * 0.8 : own) * 1.2 };
  };
  const place = () => (props.at === "center" ? "text-center" : props.at === "end" ? "text-right" : "");
  return (
    <If
      when={theme().boxes.logo}
      else={
        <Text role="header" class={`text-pretty font-bold text-title-foreground ${frame().compact ? "text-5xl leading-tight" : "text-6xl leading-tight"} ${place()}`} style={{ maxWidth: props.width ?? 760, fontFamily: headingFont(player), ...size() }}>
          {player.game().title}
        </Text>
      }
    >
      {(logo) => <Logo src={player.url(logo())} name={player.game().title} width={props.width ?? 480} />}
    </If>
  );
}

function Logo(props: { src: string; name: string; width: number }) {
  const shape = signal(0);
  return (
    <View role="header" accessibilityLabel={props.name} style={{ width: props.width, height: props.width * shape() }}>
      <Image src={props.src} class="absolute inset-0 object-contain" onLoad={({ size }) => size.width > 0 && shape.set(size.height / size.width)} />
    </View>
  );
}

/** What the title screen offers. */
function Offers(props: { player: Player; at?: Side }) {
  const { player } = props;
  const picture = () => player.game().theme.boxes.button;
  const align = () => (props.at === undefined || props.at === "start" ? "start" : "center");
  return (
    <Each of={titleActions(player)} key={(action) => action.id}>
      {(action, index) => (
        <Button
          variant={index() === 0 ? "primary" : "stage"}
          size="lg"
          align={align()}
          picture={picture() ? { view: <BoxPicture player={player} box={picture()!} />, clear: edgeOf(picture()) + 8 } : null}
          onPress={() => action().run()}
        >
          {action().label}
        </Button>
      )}
    </Each>
  );
}

/** The first screen with its parts where the theme has them. */
function Arranged(props: { player: Player }) {
  const { player } = props;
  const frame = FrameContext();
  const insets = useInsets();
  const arrange = ArrangeContext();
  const spot = (part: "title" | "title_menu") => spotOf(player.game().theme, part, frame(), frame());
  /** The system's own parts of the screen stay free. */
  const lay = (part: "title" | "title_menu") => {
    const lying = layAt(spot(part));
    const clear = insets();
    return {
      ...lying,
      paddingLeft: Math.max(lying.paddingLeft, clear.left),
      paddingRight: Math.max(lying.paddingRight, clear.right),
      paddingTop: Math.max(lying.paddingTop, clear.top),
      paddingBottom: Math.max(lying.paddingBottom, clear.bottom),
    };
  };
  const name = () => (
    <Rise order={0}>
      <View>
        <Name player={player} width={spot("title").width} at={spot("title").x} />
        {arrange?.over("title", frame)}
      </View>
    </Rise>
  );
  const offers = () => (
    <Rise order={1}>
      <View class="gap-1" style={{ width: spot("title_menu").width }}>
        <Offers player={player} at={spot("title_menu").x} />
        {arrange?.over("title_menu", frame)}
      </View>
    </Rise>
  );
  // Two at one edge are beside each other in a wide window. A narrow one has them under one another.
  const stacked = () => {
    const [title, menu] = [spot("title"), spot("title_menu")];
    return title.y === menu.y && !beside(spanOf(title, frame().width), spanOf(menu, frame().width));
  };
  const within = () => {
    const [title, menu] = [lay("title"), lay("title_menu")];
    return {
      justifyContent: menu.justifyContent,
      paddingTop: Math.min(title.paddingTop, menu.paddingTop) || Math.max(title.paddingTop, menu.paddingTop),
      paddingBottom: Math.min(title.paddingBottom, menu.paddingBottom) || Math.max(title.paddingBottom, menu.paddingBottom),
    };
  };
  const across = ({ alignItems, paddingLeft, paddingRight }: ReturnType<typeof lay>) => ({ alignItems, paddingLeft, paddingRight });
  return (
    <If
      when={frame().compact && stacked()}
      else={
        <>
          <View class="absolute inset-0" style={{ pointerEvents: "box-none", ...lay("title") }}>{name()}</View>
          <View class="absolute inset-0" style={{ pointerEvents: "box-none", ...lay("title_menu") }}>{offers()}</View>
        </>
      }
    >
      <View class="absolute inset-0 gap-9" style={{ pointerEvents: "box-none", ...within() }}>
        <View style={{ pointerEvents: "box-none", ...across(lay("title")) }}>{name()}</View>
        <View style={{ pointerEvents: "box-none", ...across(lay("title_menu")) }}>{offers()}</View>
      </View>
    </If>
  );
}

/** The first screen of a game. */
export function Title(props: { player: Player }) {
  const { player } = props;
  const arrange = ArrangeContext();
  const moved = () => {
    const { layout } = player.game().theme;
    return arrange !== null || layout.title !== undefined || layout.title_menu !== undefined;
  };
  return (
    <If when={moved()} else={<Usual player={player} />}>
      <Arranged player={player} />
    </If>
  );
}

function Usual(props: { player: Player }) {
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
        <Name player={player} />
      </Rise>
      <Rise order={1} class="w-64 gap-1">
        <Offers player={player} />
      </Rise>
    </View>
  );
}
