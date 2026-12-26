import { cleanup, type GestureResponderEvent, Image, type JSX, type KeyEvent, signal, Text, View, type ViewRef } from "nsh";
import {
  ArrangeContext,
  type Arranging as Over,
  follow,
  FrameContext,
  gameTheme,
  type PartName,
  type Player,
  type Room,
  StageView,
  Story,
  type ThemeInfo,
  TitlePicture,
  wholePart,
} from "kuroko-player-ui";

import type { Studio } from "../studio";
import { storyFont } from "../theme";
import { RING } from "../ui";
import { t } from "../words";
import { type Arranging, type Hold, type ScreenName, UPRIGHT } from "./arranging";

/** How far an arrow key moves a part, in points, and with Shift. */
const [NUDGE, STRIDE] = [1, 10];
/** How wide the sides are that a part is pulled at, in points of Studio's window. */
const GRIP = 14;
/** How far the frame is around the part, so that it covers nothing of it. */
const AROUND = 4;

export const partName = (part: PartName): string =>
  ({
    title: t("The title"),
    title_menu: t("The buttons"),
    dialogue: t("The dialogue box"),
    nameplate: t("The nameplate"),
    choices: t("The choices"),
    menu: t("The list of pages"),
  })[part];

export interface ShotProps {
  studio: Studio;
  player: Player;
  arranging: Arranging;
  screen: ScreenName;
  /** An upright window. */
  narrow?: boolean;
  /** How large it is drawn. */
  width: number;
  height: number;
}

/** The width that a window is laid out in. */
const LAID = { wide: 1280, upright: 640 } as const;

/** A screen of the game as its players see it, with a frame around each part that can be moved. */
export function Shot(props: ShotProps): JSX.Element {
  const { player, arranging } = props;
  const room = signal({ width: 0, height: 0 });
  const upright = props.narrow ?? false;
  const over: Over = {
    over: (part, room) => (
      <If when={!arranging.clean()}>
        <Frame arranging={arranging} part={part} room={room} upright={upright} />
      </If>
    ),
  };
  /** A line that the part holds on to, in points of what is drawn. */
  const guide = (axis: "x" | "y"): number | null => {
    const now = arranging.guides();
    const at = now?.upright === upright ? now[axis] : null;
    return at === null ? null : (at * room().width) / LAID[upright ? "upright" : "wide"];
  };
  return (
    <View
      role="group"
      accessibilityLabel={props.narrow ? t("In an upright window") : t("In a wide window")}
      class={`overflow-hidden rounded-(--radius-card) ${props.screen === "menu" ? "" : "bg-stage"} ${storyFont(player.game().theme)}`}
      style={{ width: props.width, height: props.height }}
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0}>
        <ArrangeContext.Provider value={over}>
          <If when={props.screen === "title"}>
            <TitlePicture player={player} width={room().width} height={room().height} />
          </If>
          <If when={props.screen === "dialogue" || props.screen === "choices"}>
            <StageView player={player} width={room().width} height={room().height} paused />
            <Story player={player} width={room().width} height={room().height} rehearsal />
          </If>
          <If when={props.screen === "menu"}>
            <MenuPages studio={props.studio} look={arranging.look()} width={room().width} narrow={props.narrow ?? false} />
          </If>
        </ArrangeContext.Provider>
      </If>
      <If when={guide("x") !== null}>
        <View class="pointer-events-none absolute inset-y-0 w-px bg-accent" style={{ left: guide("x")! }} />
      </If>
      <If when={guide("y") !== null}>
        <View class="pointer-events-none absolute inset-x-0 h-px bg-accent" style={{ top: guide("y")! }} />
      </If>
    </View>
  );
}

/** The frame a part is moved by, with its name, and its sides that make it wider. */
function Frame(props: { arranging: Arranging; part: PartName; room: () => Room; upright: boolean }): JSX.Element {
  const { arranging, part, upright } = props;
  const free = upright ? UPRIGHT[part] : { place: true, width: part !== "nameplate" };
  const frame = FrameContext();
  const size = signal({ width: 0, height: 0 });
  const chosen = () => arranging.part() === part;
  let grip: ViewRef | undefined;
  let from = { pageX: 0, pageY: 0, x: 0, y: 0, width: 0, height: 0 };
  const over = signal(false);
  const here = () => arranging.rect(part, size(), props.room(), upright);
  cleanup(arranging.place(part, upright, here));
  // As large as it is only some of a window is in view: the part that is chosen is.
  follow(
    () => arranging.zoom(),
    (zoom) => zoom === "actual" && chosen() && grip?.reveal({ vertical: "nearest", horizontal: "nearest" }),
  );
  const moves = () => arranging.moving()?.part === part;
  /** Where it is, or how wide, while that changes. */
  const told = () => {
    if (!moves()) return partName(part);
    const { offset, width } = wholePart(arranging.look(), part);
    return pulled() ? `${width} pt` : offset.join(", ");
  };
  const pulled = signal(false);
  const lift = ({ pageX, pageY }: GestureResponderEvent) => {
    arranging.choose(part);
    from = { pageX, pageY, ...here() };
    grip?.focus();
    return true;
  };
  const drag = (hold: Hold) => ({ pageX, pageY }: GestureResponderEvent) => {
    if (!free.place) return;
    const { scale } = frame();
    const by = { x: (pageX - from.pageX) / scale, y: (pageY - from.pageY) / scale };
    // A press is no move.
    if (arranging.moving() === null && Math.hypot(by.x, by.y) * scale < 3) return;
    pulled.set(hold !== "all");
    arranging.drag(part, hold, from, by, props.room(), { upright });
  };
  const nudge = (event: KeyEvent) => {
    const by = event.modifiers.shift ? STRIDE : NUDGE;
    const steps: { [key: string]: { x: number; y: number } } = {
      ArrowLeft: { x: -by, y: 0 },
      ArrowRight: { x: by, y: 0 },
      ArrowUp: { x: 0, y: -by },
      ArrowDown: { x: 0, y: by },
    };
    const step = steps[event.key];
    if (step === undefined || !free.place) return;
    // With Ctrl they pull its right side, as the hand does.
    const wider = event.modifiers.control || event.modifiers.platform;
    if (wider && (!free.width || step.x === 0)) return;
    pulled.set(wider);
    arranging.drag(part, wider ? "right" : "all", here(), step, props.room(), { upright, exactly: true });
    arranging.dropSoon();
  };
  const responder = (hold: Hold) => ({
    onStartShouldSetResponder: () => true,
    onResponderTerminationRequest: () => false,
    onResponderGrant: lift,
    onResponderMove: drag(hold),
    onResponderRelease: () => arranging.drop(),
    onResponderTerminate: () => arranging.letGo(),
  });
  const points = (value: number) => value / frame().scale;
  /** There is room for its name above it. */
  const above = () => part === "nameplate" || here().y * frame().scale > 30;
  return (
    <View
      ref={(view) => {
        grip = view;
      }}
      focusable
      role="button"
      accessibilityLabel={upright ? t("Move in the upright window: %{part}", { part: partName(part) }) : t("Move: %{part}", { part: partName(part) })}
      accessibilityHint={
        !free.place ? t("An upright window has it in its own place") : free.width ? t("Drag it, or press the arrow keys; with Ctrl they make it wider") : t("Drag it, or press the arrow keys")
      }
      accessibilityState={{ selected: chosen() }}
      class={`absolute inset-0 outline-none ${!free.place ? "cursor-pointer" : moves() ? "cursor-grabbing" : "cursor-grab"} focus-visible:bg-accent/15`}
      onMouseEnter={() => over.set(true)}
      onMouseLeave={() => over.set(false)}
      onLayout={({ bounds }) => size.set({ width: bounds.size.width, height: bounds.size.height })}
      onFocus={() => arranging.part() !== part && arranging.choose(part)}
      onPress={() => arranging.choose(part)}
      onKeyDown={nudge}
      {...responder("all")}
    >
      <View
        class={`pointer-events-none absolute rounded-sm transition-colors duration-120 ${chosen() ? "border-accent" : over() ? "border-accent/60" : "border-transparent"} ${free.place ? "" : "border-dashed"}`}
        style={{ left: points(-AROUND), right: points(-AROUND), top: points(-AROUND), bottom: points(-AROUND), borderWidth: points(1.5) }}
      />
      <If when={arranging.moving() === null ? over() : moves() && arranging.guides()?.upright === upright}>
        <View
          class="pointer-events-none absolute left-0 items-start"
          style={{ ...(above() ? { bottom: "100%", marginBottom: points(AROUND + 2) } : { top: "100%", marginTop: points(AROUND + 2) }), width: points(200) }}
        >
          <View class="bg-accent" style={{ borderRadius: points(5), paddingHorizontal: points(6), paddingVertical: points(2) }}>
            <Text class="font-[family-name:sans-serif] font-medium text-accent-foreground tabular-nums" style={{ fontSize: points(12), lineHeight: points(16) }}>{told()}</Text>
          </View>
        </View>
      </If>
      <If when={chosen() && free.width}>
        <Each of={["left", "right"] as const} key={(side) => side}>
          {(side) => (
            <View
              accessibilityElementsHidden
              class="absolute inset-y-0 cursor-ew-resize items-center justify-center"
              style={{ width: points(GRIP), [side()]: points(-AROUND - GRIP / 2) }}
              {...responder(side())}
            >
              <View
                class="rounded-full border-accent bg-accent-foreground"
                style={{ width: points(7), height: points(20), borderWidth: points(1.5) }}
              />
            </View>
          )}
        </Each>
      </If>
    </View>
  );
}

/**
 * The menu in the game's colors. Studio's window has its own, and the pages themselves can only be drawn in one set of
 * them at a time: these are a drawing.
 */
function MenuPages(props: { studio: Studio; look: ThemeInfo; width: number; narrow: boolean }): JSX.Element {
  const colors = () => gameTheme(props.look).cssVars!.light as { [token: string]: string };
  const scale = () => props.width / (props.narrow ? 640 : 1280);
  const px = (points: number) => points * scale();
  const rail = () => wholePart(props.look, "menu");
  const over = () => props.narrow || rail().anchor === "top";
  const corner = () => px(props.look.radius_px);
  const bar = (width: number, token = "foreground", high = 10) => (
    <View style={{ width: px(width), height: px(high), borderRadius: px(high / 2), backgroundColor: colors()[token] }} />
  );
  const pages = () => [90, 80, 120, 110].map((width, index) => ({ width, first: index === 0 }));
  return (
    <View
      role="image"
      accessibilityLabel={t("The menu in this look")}
      class={`absolute inset-0 ${over() ? "" : rail().anchor === "right" ? "flex-row-reverse" : "flex-row"}`}
      style={{ backgroundColor: colors()["background"], padding: px(40), gap: px(over() ? 24 : 40) }}
    >
      <If when={props.look.menu.picture}>
        {(picture) => <Image src={props.studio.url(picture())} class="absolute inset-0 object-cover" />}
      </If>
      <If when={over()}>{bar(130, "foreground", 22)}</If>
      <View
        class={over() ? "flex-row self-start" : ""}
        style={{ width: over() ? undefined : px(rail().width), gap: px(8), padding: over() ? px(5) : 0, borderRadius: corner(), backgroundColor: over() ? colors()["muted"] : undefined }}
      >
        <Each of={pages()} key={(_, index) => index}>
          {(page) => (
            <View
              class="flex-row items-center"
              style={{ height: px(46), paddingHorizontal: px(18), borderRadius: corner(), backgroundColor: page().first ? colors()[over() ? "card" : "muted"] : undefined }}
            >
              {bar(page().width * (over() ? 0.8 : 1), page().first ? "foreground" : "muted-foreground")}
            </View>
          )}
        </Each>
      </View>
      <View class="min-h-0 flex-1" style={{ gap: px(28) }}>
        <If when={!over()}>{bar(130, "foreground", 22)}</If>
        <View class="flex-1 flex-row flex-wrap content-start overflow-hidden" style={{ gap: px(20) }}>
          <Each of={[0, 1, 2, 3, 4, 5]} key={(slot) => slot}>
            {() => (
              <View
                class="overflow-hidden border"
                style={{ width: props.narrow ? "47%" : "31%", height: px(props.narrow ? 220 : 240), borderRadius: corner(), backgroundColor: colors()["card"], borderColor: colors()["border"] }}
              >
                <View class="flex-1" style={{ backgroundColor: colors()["muted"] }} />
                <View class="justify-center" style={{ height: px(66), paddingHorizontal: px(14), gap: px(8) }}>
                  {bar(70, "card-foreground")}
                  {bar(110, "muted-foreground", 8)}
                </View>
              </View>
            )}
          </Each>
        </View>
      </View>
    </View>
  );
}
