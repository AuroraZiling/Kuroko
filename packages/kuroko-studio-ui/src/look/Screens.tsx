import { cleanup, type JSX, Text, View } from "nsh";
import { type Anchor, follow, keepsOf, type PartName, type ThemeInfo, wholePart } from "kuroko-player-ui";

import type { Json } from "../native/types";
import { AssetSelect } from "../script/CardForm";
import { Dark } from "../stage/Stage";
import type { Studio } from "../studio";
import { Button, Choice, Choose, ColorInput, NumberInput, Section, Sheet, Slider, Tabs, Tooltip } from "../ui";
import { t } from "../words";
import { partName, Shot } from "./Arrange";
import { Arranging, READY, SCREENS, type ScreenName, WIDTHS, WINDOW } from "./arranging";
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
  const { screen } = arranging;
  /** A screen that the game draws itself. */
  const own = () => studio.snapshot().ui_parts[screen() === "choices" ? "choices" : screen()];
  return (
    <View class="flex-1 gap-3 p-4">
      <View class="flex-row items-start gap-3">
        {/* Both are as high: 16:9 beside 9:16. */}
        <View style={{ flexGrow: 256, flexShrink: 1, flexBasis: 0 }}>
          <Shot studio={studio} player={player} arranging={arranging} screen={screen()} />
        </View>
        <View style={{ flexGrow: 81, flexShrink: 1, flexBasis: 0 }}>
          <Shot studio={studio} player={player} arranging={arranging} screen={screen()} narrow />
        </View>
      </View>
      <Text class="text-note text-pretty text-muted-foreground">
        {own() !== undefined
          ? t("The game draws its own with %{file}. This is the player's.", { file: own()! })
          : screen() === "menu"
            ? t("A drawing of the pages for saves, settings and the others. On an upright phone the list of pages is always over them.")
            : t("Drag a part to where it is to be, or pull it at its sides. An upright window follows by itself.")}
      </Text>
    </View>
  );
}

/** Where everything is on the screens of the game, written into `theme.json`: each part by its numbers. */
export function Screens(props: { studio: Studio; arranging: Arranging }): JSX.Element {
  const { studio, arranging } = props;
  const { screen, part } = arranging;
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
        <Each of={[part()]} key={(name) => name}>
          {(name) => <PartForm studio={studio} arranging={arranging} part={name()} />}
        </Each>
      </Section>
      <Ready studio={studio} />
    </Sheet>
  );
}

/** Where a part is, how wide, and what it is drawn with. */
function PartForm(props: { studio: Studio; arranging: Arranging; part: PartName }): JSX.Element {
  const { studio, arranging, part } = props;
  const now = () => wholePart(arranging.look(), part);
  const given = () => arranging.given(part);
  const keeps = () => keepsOf(now().anchor);
  const places = part === "nameplate" ? (["top-left", "top", "top-right"] as const) : ANCHORS;
  /** Its usual distance to what it is put to, until it has one of its own. */
  const put = (anchor: Anchor) => {
    const { width } = given() ?? {};
    arranging.set(part, { anchor, ...(width === undefined ? {} : { width }) });
  };
  const shift = (at: 0 | 1, value: number | null) => {
    if (value === null) return;
    const [x, y] = now().offset;
    arranging.change(part, { anchor: now().anchor, offset: at === 0 ? [Math.round(value), y] : [x, Math.round(value)] });
  };
  const undo = t("%{part}: as the player has it", { part: partName(part) });
  const across = () => ({ start: t("From the left"), center: t("Right of the middle"), end: t("From the right") })[keeps().x];
  const down = () => ({ start: t("From the top"), center: t("Below the middle"), end: t("From the bottom") })[keeps().y];
  return (
    <View class="gap-2.5">
      <If when={part !== "menu"} else={<Rail arranging={arranging} undo={undo} />}>
        <Own label={t("Place")} own={given()?.anchor !== undefined || given()?.offset !== undefined} undo={undo} onReset={() => arranging.set(part, null)}>
          <View class="flex-row flex-wrap items-center gap-x-5 gap-y-2">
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
            <View class="gap-1.5">
              <Offset label={across()} value={now().offset[0]} onChange={(value) => shift(0, value)} />
              <Offset label={part === "nameplate" ? t("Below the edge") : down()} value={now().offset[1]} onChange={(value) => shift(1, value)} />
            </View>
          </View>
        </Own>
        <If when={part !== "nameplate"}>
          <Own
            label={t("Width")}
            hint={t("Where the window has room for it.")}
            own={given()?.width !== undefined}
            undo={t("%{part}: as wide as the player has it", { part: partName(part) })}
            onReset={() => {
              const { width: _, ...rest } = given() ?? {};
              arranging.set(part, Object.keys(rest).length > 0 ? rest : null);
            }}
          >
            <Slider
              label={t("Width")}
              min={WIDTHS[0]}
              max={WIDTHS[1]}
              step={10}
              format={(value) => `${value} pt`}
              value={now().width}
              onChange={(width) => arranging.change(part, { width })}
            />
          </Own>
        </If>
      </If>
      <Drawn studio={studio} part={part} />
    </View>
  );
}

const SPOT = { start: "items-start", center: "items-center", end: "items-end" } as const;
const STAND = { start: "justify-start", center: "justify-center", end: "justify-end" } as const;

function Offset(props: { label: string; value: number; onChange: (value: number | null) => void }): JSX.Element {
  return (
    <View class="flex-row items-center gap-2.5">
      <Text class="w-38 text-note text-muted-foreground">{props.label}</Text>
      <NumberInput label={props.label} class="w-24" value={props.value} onChange={props.onChange} />
    </View>
  );
}

/** Where the list of pages is. It reaches from edge to edge. */
function Rail(props: { arranging: Arranging; undo: string }): JSX.Element {
  const { arranging } = props;
  const now = () => wholePart(arranging.look(), "menu");
  const given = () => arranging.given("menu");
  return (
    <>
      <Own label={t("Place")} own={given()?.anchor !== undefined} undo={props.undo} onReset={() => arranging.set("menu", null)}>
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
          onReset={() => arranging.set("menu", given()?.anchor ? { anchor: given()!.anchor } : null)}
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
    </>
  );
}

/** The pictures and colors of a part. */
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
  const color = (label: string, name: "title_text" | "choice_bg" | "choice_text", usual: () => string, alpha = false) => (
    <Own label={label} own={theme().tokens[name] !== undefined} undo={t("%{what}: as it would be", { what: label })} onReset={() => studio.setTheme(["tokens", name], null)}>
      <ColorInput label={label} alpha={alpha} swatches={swatches()} value={look()[name] ?? usual()} onChange={(value) => studio.setTheme(["tokens", name], value)} />
    </Own>
  );
  switch (part) {
    case "title":
      return (
        <>
          {picture(t("Logo"), ["boxes", "logo"], () => look().boxes.logo, t("The title as text"), t("A picture in the place of the title, as wide as the part."))}
          <If when={look().boxes.logo === undefined}>
            <Own
              label={t("Text size")}
              own={theme().typography.title_font_size !== undefined}
              undo={t("%{what}: as it would be", { what: t("Text size") })}
              onReset={() => studio.setTheme(["typography", "title_font_size"], null)}
            >
              <Slider
                label={t("Size of the title")}
                min={24}
                max={160}
                format={(value) => `${value} pt`}
                value={look().title_font_size ?? 60}
                onChange={(value) => studio.setTheme(["typography", "title_font_size"], value)}
              />
            </Own>
            {color(t("Color"), "title_text", () => "#f5f5f7")}
          </If>
        </>
      );
    case "title_menu":
      return <Box studio={studio} name="button" title={t("Picture under each button")} />;
    case "dialogue":
      return <Box studio={studio} name="dialogue" title={t("Picture of the box")} />;
    case "nameplate":
      return <Box studio={studio} name="nameplate" title={t("Picture of the nameplate")} />;
    case "choices":
      return (
        <>
          {color(t("Color"), "choice_bg", () => look().dialogue_bg, true)}
          {color(t("Color of the text"), "choice_text", () => look().dialogue_text)}
          <Box studio={studio} name="choice" title={t("Picture under each option")} />
        </>
      );
    case "menu":
      return picture(t("Picture"), ["menu", "picture"], () => look().menu.picture, t("The plain color"), t("Behind the pages, over the whole window."));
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
                <Text class={`px-1 text-note text-foreground ${chosen() ? "font-semibold" : "font-medium"}`}>{t(ready().name)}</Text>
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
