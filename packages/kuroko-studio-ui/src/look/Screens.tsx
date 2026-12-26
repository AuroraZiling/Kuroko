import { cleanup, type JSX, Scroll, signal, Text, View, type ViewRef } from "nsh";
import { type Anchor, follow, keepsOf, type PartName, type ThemeInfo, wholePart } from "kuroko-player-ui";

import type { Json } from "../native/types";
import { AssetSelect } from "../script/AssetSelect";
import { Dark } from "../stage/Stage";
import type { Studio } from "../studio";
import { Button, Choice, ChoiceTitle, Choose, ColorInput, IconButton, NumberInput, Section, Sheet, Slider, Tabs, Tooltip } from "../ui";
import { t } from "../words";
import { Shot } from "./Arrange";
import { Arranging, partName, READY, SCREENS, type ScreenName, UPRIGHT, WIDTHS, WINDOW } from "./arranging";
import { colorsOf } from "./colors";
import { Own } from "./Own";
import { Sample } from "./sample";
import { Box } from "./Theme";

const ANCHORS: readonly Anchor[] = ["top-left", "top", "top-right", "left", "center", "right", "bottom-left", "bottom", "bottom-right"];

const anchorName = (anchor: Anchor): string =>
  ({
    "top-left": t("Top left"),
    top: t("Top"),
    "top-right": t("Top right"),
    left: t("Left"),
    center: t("In the middle"),
    right: t("Right"),
    "bottom-left": t("Bottom left"),
    bottom: t("Bottom"),
    "bottom-right": t("Bottom right"),
  })[anchor];

/** How wide the two windows are for their height, and how high both are drawn as large as they are. */
const [WIDE, TALL, ACTUAL] = [16 / 9, 9 / 16, WINDOW.height];
/** The room between them, and around them. */
const [BETWEEN, AROUND] = [12, 16];
/** What the way to one of them by itself takes below it. */
const BELOW = 40;

/** The screens of the game as they are arranged, in a wide window and in an upright one. Parts are dragged on them. */
export function ScreensPreview(props: { studio: Studio; arranging: Arranging }): JSX.Element {
  const { studio, arranging } = props;
  let sample: Sample | null = null;
  try {
    sample = new Sample(studio);
  } catch (error) {
    console.warn("the screens cannot be shown:", error);
  }
  if (sample === null) return <View class="p-4"><View class="aspect-video"><Dark studio={studio} /></View></View>;
  const { player } = sample;
  cleanup(() => sample.close());
  const show = (screen: ScreenName) => sample.show(screen === "choices" ? "choice" : "line");
  show(arranging.screen());
  follow(arranging.screen, show);
  follow(arranging.look, (look) => player.dress(look));
  player.dress(arranging.look());
  const { screen, shape, zoom, snapping, clean } = arranging;
  const room = signal({ width: 0, height: 0 });
  /** How high the windows are drawn. */
  const high = () => {
    if (zoom() === "actual") return ACTUAL;
    const [width, height] = [room().width - 2 * AROUND, room().height];
    const across = shape() === "both" ? (width - BETWEEN) / (WIDE + TALL) : width / (shape() === "wide" ? WIDE : TALL);
    return Math.max(0, Math.min(across, height));
  };
  /** Both are only as large as they fit beside each other, and the room above and below is free: one by itself is larger. */
  const small = () => zoom() === "fit" && shape() === "both" && room().height - high() > 2 * BELOW;
  const larger = (one: "wide" | "upright", label: string) => (
    <If when={small()}>
      <Button size="sm" variant="ghost" icon="expand" onPress={() => shape.set(one)}>{label}</Button>
    </If>
  );
  /** What can be done on the picture. */
  const hint = () => {
    if (own() !== undefined) return t("The game draws its own with %{file}. This is the player's.", { file: own()! });
    if (screen() === "menu") return t("A drawing of the pages for saves, settings and the others. On an upright phone the list of pages is always over them.");
    if (clean()) return t("This is what players see. Nothing on it can be moved.");
    if (shape() === "upright" && !UPRIGHT[arranging.part()].place) return t("An upright window has it in its own place.");
    return t("Drag a part to where it is to be, or pull it at its sides. Both windows share one arrangement.");
  };
  /** A screen that the game draws itself. */
  const own = () => studio.snapshot().ui_parts[screen() === "choices" ? "choices" : screen()];
  return (
    <View class="flex-1">
      <View role="toolbar" accessibilityLabel={t("The picture of the screens")} class="h-11 flex-row items-center gap-1.5 px-4">
        <Tabs
          size="sm"
          label={t("Windows||the game's")}
          value={shape()}
          onChange={shape.set}
          items={[
            { value: "both", label: t("Both") },
            { value: "wide", label: t("Wide") },
            { value: "upright", label: t("Upright") },
          ]}
        />
        <View class="flex-1" />
        <Tabs
          size="sm"
          label={t("Size of the picture")}
          value={zoom()}
          onChange={zoom.set}
          items={[
            { value: "fit", label: t("Fit") },
            { value: "actual", label: t("Actual size") },
          ]}
        />
        <IconButton size="sm" icon="magnet" label={t("Hold on to middles and to other parts")} pressed={snapping()} onPress={() => snapping.update((on) => !on)} />
        <IconButton size="sm" icon="eye" label={t("Only what players see")} pressed={clean()} onPress={() => clean.update((on) => !on)} />
      </View>
      <View class="flex-1" onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}>
        <Scroll class="flex-1" contentClass="grow justify-center" scrollable={zoom() === "actual"}>
          <Scroll horizontal scrollable={zoom() === "actual"} contentClass="grow flex-row items-start justify-center gap-3 px-4">
            <If when={room().width > 0 && shape() !== "upright"}>
              <View class="items-center gap-2">
                <Shot studio={studio} player={player} arranging={arranging} screen={screen()} width={high() * WIDE} height={high()} />
                {larger("wide", t("Wide, larger"))}
              </View>
            </If>
            <If when={room().width > 0 && shape() !== "wide"}>
              <View class="items-center gap-2">
                <Shot studio={studio} player={player} arranging={arranging} screen={screen()} width={high() * TALL} height={high()} narrow />
                {larger("upright", t("Upright, larger"))}
              </View>
            </If>
          </Scroll>
        </Scroll>
      </View>
      <Text class="px-4 py-3 text-note text-pretty text-muted-foreground">{hint()}</Text>
    </View>
  );
}

/** Where everything is on the screens of the game, written into `theme.json`: each part by its numbers. */
export function Screens(props: { studio: Studio; arranging: Arranging }): JSX.Element {
  const { studio, arranging } = props;
  const { screen, part } = arranging;
  let form: ViewRef | undefined;
  // A part that is chosen on the picture shows what it has here.
  follow(part, () => form?.reveal({ vertical: "nearest" }));
  return (
    <Sheet>
      <Section title={t("Screen")}>
        <View class="flex-row">
          <Tabs
            label={t("Screen")}
            value={screen()}
            onChange={(name) => arranging.open(name)}
            items={[
              { value: "title", label: t("Title screen") },
              { value: "dialogue", label: t("Dialogue") },
              { value: "choices", label: t("Choices") },
              { value: "menu", label: t("Menu") },
            ]}
          />
        </View>
      </Section>
      <Section
        title={SCREENS[screen()].length > 1 ? t("Part") : partName(part())}
        actions={
          <If when={SCREENS[screen()].length > 1}>
            <Tabs
              label={t("Part of the screen")}
              value={part()}
              onChange={(name) => arranging.choose(name)}
              items={SCREENS[screen()].map((value) => ({ value, label: partName(value) }))}
            />
          </If>
        }
      >
        <View
          ref={(view) => {
            form = view;
          }}
        >
          <Each of={[part()]} key={(name) => name}>
            {(name) => <PartForm studio={studio} arranging={arranging} part={name()} />}
          </Each>
        </View>
      </Section>
      <Ready studio={studio} />
    </Sheet>
  );
}

/** Where a part is, how wide, and what it is drawn with: its place, its size, its letters, its color and what is behind it. */
function PartForm(props: { studio: Studio; arranging: Arranging; part: PartName }): JSX.Element {
  const { studio, arranging, part } = props;
  const now = () => wholePart(arranging.look(), part);
  const given = () => arranging.given(part);
  const keeps = () => keepsOf(now().anchor);
  const places = part === "nameplate" ? (["top-left", "top", "top-right"] as const) : ANCHORS;
  /** Its usual distance to what it is put to, until it has one of its own. */
  const put = (anchor: Anchor) => arranging.change(part, { anchor, offset: null });
  /** What each distance is as long as the theme has none of its own. */
  const usual = () => wholePart({ ...arranging.look(), layout: { [part]: { anchor: now().anchor } } }, part).offset;
  const shift = (at: 0 | 1, value: number | null) => {
    if (value === null) return;
    const [x, y] = now().offset;
    const offset: [number, number] = at === 0 ? [Math.round(value), y] : [x, Math.round(value)];
    const plain = wholePart({ ...arranging.look(), layout: {} }, part).anchor === now().anchor;
    // As it would be, nothing of it is written.
    if (offset.every((points, axis) => points === usual()[axis])) arranging.forget(part, plain ? ["anchor", "offset"] : ["offset"]);
    else arranging.change(part, { anchor: now().anchor, offset });
  };
  /** Changes something with a control: `theirs` is what somebody else made of it while the writer was at it. */
  const settle = (label: string, mine: number | null, theirs: number | null | undefined, change: () => void) =>
    studio.unlessChanged(`${partName(part)}, ${label}`, String(mine), theirs === undefined ? undefined : String(theirs), change);
  const undo = t("%{part}: as the player has it", { part: partName(part) });
  const across = () => ({ start: t("From the left"), center: t("Right of center"), end: t("From the right") })[keeps().x];
  const down = () => ({ start: t("From the top"), center: t("Below center"), end: t("From the bottom") })[keeps().y];
  const distance = (at: 0 | 1, label: () => string) => (
    <Own label={label()} own={now().offset[at] !== usual()[at]} undo={t("%{what}: as it would be", { what: label() })} onReset={() => shift(at, usual()[at])}>
      <NumberInput label={label()} value={now().offset[at]} onChange={(value, theirs) => settle(label(), value, theirs, () => shift(at, value))} />
    </Own>
  );
  return (
    <View class="gap-4">
      <If when={part !== "menu"} else={<Rail arranging={arranging} undo={undo} />}>
        <Group ruled={false}>
          <Own label={t("Place")} own={given()?.anchor !== undefined || given()?.offset !== undefined} undo={undo} onReset={() => arranging.forget(part, ["anchor", "offset"])}>
            <Choose label={t("What it keeps to")} class="grid w-27 grid-cols-3 gap-1">
              <Each of={places} key={(anchor) => anchor}>
                {(anchor) => (
                  <Choice label={anchorName(anchor())} chosen={now().anchor === anchor()} onChoose={() => put(anchor())} class="h-6.5 p-1">
                    <View class={`flex-1 ${SPOT[keepsOf(anchor()).x]} ${part === "nameplate" ? "justify-center" : STAND[keepsOf(anchor()).y]}`}>
                      <View class={`h-1.5 w-2.5 rounded-xs ${now().anchor === anchor() ? "bg-accent" : "bg-faint"}`} />
                    </View>
                    <Tooltip label={anchorName(anchor())} />
                  </Choice>
                )}
              </Each>
            </Choose>
          </Own>
          {distance(0, across)}
          {distance(1, () => (part === "nameplate" ? t("Below the edge") : down()))}
        </Group>
        <If when={part !== "nameplate"}>
          <Group>
            <Own
              label={t("Width")}
              hint={t("Where the window has room for it.")}
              own={given()?.width !== undefined}
              undo={t("%{part}: as wide as the player has it", { part: partName(part) })}
              onReset={() => arranging.forget(part, ["width"])}
            >
              <Slider
                label={t("Width")}
                min={WIDTHS[0]}
                max={WIDTHS[1]}
                step={10}
                format={(value) => `${value} pt`}
                value={now().width}
                onChange={(width, theirs) => settle(t("Width"), width, theirs, () => arranging.change(part, { width }))}
              />
            </Own>
          </Group>
        </If>
      </If>
      <Drawn studio={studio} part={part} />
    </View>
  );
}

const SPOT = { start: "items-start", center: "items-center", end: "items-end" } as const;
const STAND = { start: "justify-start", center: "justify-center", end: "justify-end" } as const;

/** What belongs together of a part. The first is where it is; a line parts the others from what is above them. */
function Group(props: { ruled?: boolean; children: JSX.Element }): JSX.Element {
  return <View class={`gap-2.5 ${props.ruled === false ? "" : "border-t border-border pt-4"}`}>{props.children}</View>;
}

/** Where the list of pages is. It reaches from edge to edge. */
function Rail(props: { arranging: Arranging; undo: string }): JSX.Element {
  const { arranging } = props;
  const now = () => wholePart(arranging.look(), "menu");
  const given = () => arranging.given("menu");
  return (
    <Group ruled={false}>
      <Own label={t("Place")} own={given()?.anchor !== undefined} undo={props.undo} onReset={() => arranging.forget("menu", ["anchor", "offset"])}>
        <View class="flex-row">
          <Tabs
            label={t("Place of the list")}
            value={now().anchor}
            onChange={(anchor) => arranging.change("menu", { anchor })}
            items={[
              { value: "left", label: t("Left") },
              { value: "top", label: t("Top") },
              { value: "right", label: t("Right") },
            ]}
          />
        </View>
      </Own>
      <If when={now().anchor !== "top"}>
        <Own
          label={t("Width")}
          own={given()?.width !== undefined}
          undo={t("%{part}: as wide as the player has it", { part: partName("menu") })}
          onReset={() => arranging.forget("menu", ["width"])}
        >
          <Slider
            label={t("Width")}
            min={WIDTHS[0]}
            max={420}
            step={4}
            format={(value) => `${value} pt`}
            value={now().width}
            onChange={(width) => arranging.change("menu", { width })}
          />
        </Own>
      </If>
    </Group>
  );
}

/** The letters, the colors and the pictures of a part. */
function Drawn(props: { studio: Studio; part: PartName }): JSX.Element {
  const { studio, part } = props;
  const look = () => studio.snapshot().look;
  const theme = () => studio.snapshot().theme;
  const swatches = () => colorsOf(studio.snapshot());
  /** A picture of the game, and its name in the scripts' way. */
  const picture = (label: string, path: readonly string[], file: () => string | undefined, plain: string, hint?: string) => {
    const key = () => studio.snapshot().assets.find((asset) => asset.file === file())?.key ?? file() ?? null;
    return (
      <Own label={label} hint={hint} own={file() !== undefined} undo={t("%{what}: none", { what: label })} onReset={() => studio.setTheme(path, null)}>
        <AssetSelect studio={studio} label={label} kind="ui" value={key()} placeholder={plain} onChange={(image) => studio.setTheme(path, image)} />
      </Own>
    );
  };
  /** A number of the theme, with what it is as long as the theme says nothing. */
  const number = (label: string, path: readonly [string, string], value: () => number, range: { min: number; max: number; step?: number }, format: (value: number) => string) => (
    <Own
      label={label}
      own={(theme() as unknown as { [part: string]: { [key: string]: unknown } | undefined })[path[0]]?.[path[1]] !== undefined}
      undo={t("%{what}: as it would be", { what: label })}
      onReset={() => studio.setTheme(path, null)}
    >
      <Slider
        label={label}
        {...range}
        format={format}
        value={value()}
        onChange={(value, theirs) => studio.unlessChanged(label, format(value), theirs === undefined ? undefined : format(theirs), () => studio.setTheme(path, Math.round(value * 100) / 100))}
      />
    </Own>
  );
  const points = (value: number) => `${value} pt`;
  const color = (label: string, name: "title_text" | "choice_bg" | "choice_text" | "dialogue_text" | "dialogue_bg" | "nameplate_bg", usual: () => string, alpha = false) => (
    <Own label={label} own={theme().tokens[name] !== undefined} undo={t("%{what}: as it would be", { what: label })} onReset={() => studio.setTheme(["tokens", name], null)}>
      <ColorInput
        label={label}
        alpha={alpha}
        swatches={swatches()}
        value={look()[name] ?? usual()}
        onChange={(value, theirs) => studio.unlessChanged(label, value, theirs, () => studio.setTheme(["tokens", name], value))}
      />
    </Own>
  );
  switch (part) {
    case "title":
      return (
        <>
          <If when={look().boxes.logo === undefined}>
            <Group>
              {number(t("Text size"), ["typography", "title_font_size"], () => look().title_font_size ?? 60, { min: 24, max: 160 }, points)}
              {color(t("Color of the text"), "title_text", () => "#f5f5f7")}
            </Group>
          </If>
          <Group>{picture(t("Logo"), ["boxes", "logo"], () => look().boxes.logo, t("The title as text"), t("A picture in the place of the title, as wide as the part."))}</Group>
        </>
      );
    case "title_menu":
      return <Group><Box studio={studio} name="button" title={t("Picture under each button")} /></Group>;
    case "dialogue":
      return (
        <>
          <Group>
            {number(t("Lines"), ["dialogue", "lines"], () => look().dialogue_lines, { min: 1, max: 8 }, String)}
            {number(t("Text size"), ["typography", "dialogue_font_size"], () => look().dialogue_font_size, { min: 14, max: 40 }, points)}
            {number(t("Line height"), ["typography", "line_height"], () => look().line_height, { min: 1, max: 2.4, step: 0.05 }, (value) => `×${value.toFixed(2)}`)}
          </Group>
          <Group>
            {color(t("Color of the text"), "dialogue_text", () => look().dialogue_text)}
            {color(t("Color behind it"), "dialogue_bg", () => look().dialogue_bg, true)}
          </Group>
          <Group><Box studio={studio} name="dialogue" title={t("Picture of the box")} /></Group>
        </>
      );
    case "nameplate":
      return (
        <>
          <Group>{color(t("Color behind it"), "nameplate_bg", () => look().nameplate_bg)}</Group>
          <Group><Box studio={studio} name="nameplate" title={t("Picture of the nameplate")} /></Group>
        </>
      );
    case "choices":
      return (
        <>
          <Group>
            {color(t("Color of the text"), "choice_text", () => look().dialogue_text)}
            {color(t("Color behind it"), "choice_bg", () => look().dialogue_bg, true)}
          </Group>
          <Group><Box studio={studio} name="choice" title={t("Picture under each option")} /></Group>
        </>
      );
    case "menu":
      return <Group>{picture(t("Picture"), ["menu", "picture"], () => look().menu.picture, t("The plain color"), t("Behind the pages, over the whole window."))}</Group>;
  }
}

/** Arrangements to begin with. */
function Ready(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const now = () => JSON.stringify(sorted(studio.snapshot().look.layout));
  return (
    <Section title={t("All screens at once")} hint={t("To begin with. Ctrl+Z brings back what was there.")}>
      <Choose label={t("Arrangements")} class="grid grid-cols-3 gap-3">
        <Each of={READY} key={({ name }) => name}>
          {(ready) => {
            const chosen = () => now() === JSON.stringify(sorted(ready().layout));
            return (
              <Choice
                label={t(ready().name)}
                chosen={chosen()}
                onChoose={() => studio.setTheme(["layout"], Object.keys(ready().layout).length > 0 ? (ready().layout as Json) : null)}
                class="gap-1.5 p-1.5 pb-2"
              >
                <Sketch look={{ ...studio.snapshot().look, layout: ready().layout }} />
                <ChoiceTitle chosen={chosen()} class="px-1 text-note">{t(ready().name)}</ChoiceTitle>
              </Choice>
            );
          }}
        </Each>
      </Choose>
    </Section>
  );
}

const sorted = (value: unknown): unknown =>
  value !== null && typeof value === "object" && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value).filter(([, part]) => part !== undefined).sort(([a], [b]) => (a < b ? -1 : 1)).map(([key, part]) => [key, sorted(part)]))
    : value;

/** The parts of two screens, each as a block: the title screen, and what is said and chosen. */
function Sketch(props: { look: ThemeInfo }): JSX.Element {
  const block = (part: PartName, height: number, filled = false, over = 0) => {
    const { anchor, offset, width } = wholePart(props.look, part);
    const { x, y } = keepsOf(anchor);
    const room = WINDOW.height - over;
    const wide = part === "title" ? width / 2 : width;
    const left = x === "start" ? offset[0] : x === "end" ? WINDOW.width - offset[0] - wide : (WINDOW.width - wide) / 2 + offset[0];
    const top = y === "start" ? offset[1] : y === "end" ? room - offset[1] - height : (room - height) / 2 + offset[1];
    const percent = (value: number, whole: number) => `${(value / whole) * 100}%`;
    return (
      <View
        class={`absolute rounded-xs ${filled ? "bg-accent/70" : "bg-faint/60"}`}
        style={{ left: percent(left, WINDOW.width), top: percent(top, WINDOW.height), width: percent(wide, WINDOW.width), height: percent(height, WINDOW.height) } as object}
      />
    );
  };
  const beside = () => /left|right/.test(wholePart(props.look, "dialogue").anchor);
  return (
    <View class="flex-row items-start gap-1.5" accessibilityElementsHidden>
      <View class="flex-1">
        <View class="aspect-video overflow-hidden rounded-sm bg-muted">
          {block("title", 90)}
          {block("title_menu", 170, true)}
        </View>
      </View>
      <View class="flex-1">
        <View class="aspect-video overflow-hidden rounded-sm bg-muted">
          {block("dialogue", beside() ? 300 : 200)}
          {block("choices", 150, true, beside() ? 0 : 200)}
        </View>
      </View>
    </View>
  );
}
