import { Image, type JSX, signal, Text, View } from "nsh";
import { StudioProject } from "kuroko/studio";
import { type BoxImage, type Boxes, gameTheme, type MenuColors, plain, textOn } from "kuroko-player-ui";

import { pickAsset } from "../files";
import { lookOf } from "../library/items";
import { AssetSelect } from "../script/CardForm";
import type { Json, ThemeInfo } from "../native/types";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { storyFont, wear } from "../theme";
import {
  Button,
  Choice,
  ChoiceTitle,
  Choose,
  ColorInput,
  Field,
  Icon,
  IconButton,
  type Option,
  say,
  Section,
  Sheet,
  Slider,
  Suggest,
  Tabs,
} from "../ui";
import { listed } from "../wording";
import { t, told, w } from "../words";
import { colorsOf, hardToRead } from "./colors";
import { Own } from "./Own";
import { Edges, InterfaceSounds, ReaderFonts, ScriptFonts } from "./Words";

const PRESETS = StudioProject.presets() as ThemeInfo[];
const TITLES: { [preset: string]: string } = {
  "glass-light": w("Glass"),
  "noir-suspense": w("Noir"),
  "paper-novel": w("Paper"),
  "cyber-neon": w("Neon"),
};
const FONTS: Option[] = [
  { value: "sans", title: w("Sans serif") },
  { value: "serif", title: w("Serif") },
  { value: "mono", title: w("Monospace") },
];

/** What a game can have otherwise than its preset: where `theme.json` keeps it, and what it is called. */
const VALUES = {
  accent: { path: ["tokens", "accent"], title: w("Accent") },
  dialogue_bg: { path: ["tokens", "dialogue_bg"], title: w("Dialogue box") },
  dialogue_text: { path: ["tokens", "dialogue_text"], title: w("Dialogue text") },
  nameplate_bg: { path: ["tokens", "nameplate_bg"], title: w("Nameplate") },
  read_text: { path: ["tokens", "read_text"], title: w("Text read before") },
  radius_px: { path: ["tokens", "radius_px"], title: w("Corners") },
  backdrop_blur_px: { path: ["tokens", "backdrop_blur_px"], title: w("Blur behind") },
  font_family: { path: ["typography", "font_family"], title: w("Font") },
  title_font_family: { path: ["typography", "title_font_family"], title: w("Headings") },
  dialogue_font_size: { path: ["typography", "dialogue_font_size"], title: w("Size") },
  line_height: { path: ["typography", "line_height"], title: w("Line height") },
  reader_fonts: { path: ["typography", "reader_fonts"], title: w("Fonts for the player") },
  outline: { path: ["typography", "outline"], title: w("Text outline") },
  shadow: { path: ["typography", "shadow"], title: w("Shadow") },
  glow: { path: ["typography", "glow"], title: w("Shadow") },
  dialogue_position: { path: ["dialogue", "position"], title: w("Place") },
  dialogue_width_px: { path: ["dialogue", "width_px"], title: w("Width") },
  dialogue_lines: { path: ["dialogue", "lines"], title: w("Lines") },
  face_side: { path: ["dialogue", "face", "side"], title: w("Side of the face") },
  face_size_px: { path: ["dialogue", "face", "size_px"], title: w("Size of the face") },
  menu_background: { path: ["menu", "background"], title: w("Background") },
  menu_foreground: { path: ["menu", "foreground"], title: w("Text") },
  menu_card: { path: ["menu", "card"], title: w("Panels") },
  menu_muted: { path: ["menu", "muted"], title: w("Quiet areas") },
  menu_muted_foreground: { path: ["menu", "muted_foreground"], title: w("Quiet text") },
  menu_border: { path: ["menu", "border"], title: w("Lines between") },
} as const;
type Name = keyof typeof VALUES;
/** The parts of `theme.json` that all of them are in. */
const PARTS = ["tokens", "typography", "dialogue", "menu"] as const;
/** The colors of the menus, by what the theme calls each. */
const MENU: { name: Extract<Name, `menu_${string}`>; hint: string }[] = [
  { name: "menu_background", hint: w("The others follow from it, until they have a color of their own.") },
  { name: "menu_foreground", hint: w("What stands on it.") },
  { name: "menu_card", hint: w("Behind saves and settings.") },
  { name: "menu_muted", hint: w("What is not chosen.") },
  { name: "menu_muted_foreground", hint: w("Dates, and what explains something.") },
  { name: "menu_border", hint: "" },
];
const HEIGHTS = [
  { value: "top", label: w("Top") },
  { value: "center", label: w("Middle") },
  { value: "bottom", label: w("Bottom") },
] as const;
const SIDES = [
  { value: "left", label: w("Left") },
  { value: "right", label: w("Right") },
] as const;
type Color = "accent" | "dialogue_bg" | "dialogue_text" | "nameplate_bg";

/** What a value is called among all of them. */
const called = (name: Name): string => {
  const [part] = VALUES[name].path;
  const title = t(VALUES[name].title).toLowerCase();
  return part === "menu" ? t("%{title} of the menus", { title }) : part === "dialogue" ? t("%{title} of the box", { title }) : title;
};

const HARD = {
  bright: w("On a bright picture the text is hard to read. Let less of it through the box, or change the text."),
  dark: w("On a dark picture the text is hard to read. Let less of it through the box, or change the text."),
  any: w("The text is hard to read on this box. Take colors that are further apart."),
} as const;

/** How the game's words, boxes and menus look. The stage beside it shows every change. */
export function Theme(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const theme = () => studio.snapshot().theme;
  const look = () => studio.snapshot().look;
  const preset = () => PRESETS.find(({ preset }) => preset === look().preset) ?? PRESETS[0]!;
  /** `theirs` is what somebody else made of it while the writer was at it. */
  const set = (name: Name, value: Json, theirs?: string | number) =>
    studio.unlessChanged(t(VALUES[name].title), String(value), theirs === undefined ? undefined : String(theirs), () => void studio.setTheme(VALUES[name].path, value));
  /** What `theme.json` says itself. */
  const given = (name: Name): unknown =>
    VALUES[name].path.reduce<unknown>((value, key) => (value as { [key: string]: unknown } | undefined)?.[key], theme());
  /** Shows a value before it is chosen. */
  const trial = (change: Partial<ThemeInfo>) => wear({ ...look(), ...change });
  const own = (name: Name) => {
    const start = name === "title_font_family" ? undefined : (preset() as unknown as { [name: string]: unknown })[name];
    return given(name) !== undefined && given(name) !== start;
  };
  const changed = () => (Object.keys(VALUES) as Name[]).filter(own);
  const drop = () => {
    const before = theme();
    const mine = PARTS.filter((part) => before[part] !== undefined);
    for (const part of mine) studio.setTheme([part], null);
    say({
      title: t("Everything is as the preset has it"),
      action: {
        label: t("Put mine back"),
        run: () => {
          for (const part of mine) studio.setTheme([part], before[part] as Json);
        },
      },
    });
  };
  const row = (name: Name, control: JSX.Element, hint?: string) => (
    <Own label={t(VALUES[name].title)} hint={hint} own={own(name)} undo={t("%{title}: as the preset has it", { title: t(VALUES[name].title) })} onReset={() => set(name, null)}>
      {control}
    </Own>
  );
  const color = (name: Color, hint: string, alpha = false) =>
    row(
      name,
      <ColorInput
        label={t(VALUES[name].title)}
        alpha={alpha}
        swatches={colorsOf(studio.snapshot())}
        value={look()[name]}
        onInput={(value) => trial({ [name]: value })}
        onChange={(value, theirs) => set(name, value, theirs)}
      />,
      hint,
    );
  // An outline can be read on every picture.
  const hard = () => (look().outline ? null : hardToRead(look().dialogue_text, look().dialogue_bg));
  /** A color of the menus that moves: the small menu shows it before it is chosen. */
  const moving = signal<MenuColors>({});
  const menus = () => gameTheme({ ...look(), menu: { ...look().menu, ...moving() } }).cssVars!.light as { [token: string]: string };
  const menuColor = ({ name, hint }: (typeof MENU)[number]) => {
    const key = VALUES[name].path[1];
    return row(
      name,
      <ColorInput
        label={t("Menus, %{title}", { title: t(VALUES[name].title).toLowerCase() })}
        swatches={colorsOf(studio.snapshot())}
        value={menus()[key.replaceAll("_", "-")]!}
        onInput={(value) => moving.set({ [key]: value })}
        onChange={(value) => {
          moving.set({});
          set(name, value);
        }}
      />,
      hint ? t(hint) : undefined,
    );
  };
  const fonts = (): Option[] => [
    ...told(FONTS),
    ...studio.snapshot().assets.filter(({ kind }) => kind === "font").map(({ file, key }) => ({ value: file, title: key, group: t("In the game") })),
  ];
  const bringFont = async (name: "font_family" | "title_font_family") => {
    const from = await pickAsset("font");
    const file = from && studio.importAsset("font", null, from);
    if (file) set(name, file);
  };
  const font = (name: "font_family" | "title_font_family", hint: string) =>
    row(
      name,
      <View class="flex-row items-center gap-1">
        <Suggest class="flex-1" label={t(VALUES[name].title)} options={fonts()} value={look()[name]} onChange={(value) => set(name, value || null)} />
        <IconButton icon="export" label={t("Import a font file for %{title}", { title: t(VALUES[name].title).toLowerCase() })} onPress={() => void bringFont(name)} />
      </View>,
      hint,
    );
  return (
    <Sheet>
      <Section title={t("Preset")} hint={t("The box, its shape and the colors of the menus. Everything below starts from it.")}>
        <View class="@container gap-3">
          <Choose label={t("Preset")} class="grid grid-cols-2 gap-3 @min-[620px]:grid-cols-4">
            <Each of={PRESETS} key={({ preset }) => preset}>
              {(preset) => (
                <Preset
                  studio={studio}
                  rehearsal={rehearsal}
                  look={preset()}
                  chosen={look().preset === preset().preset}
                  onChoose={() => studio.setTheme(["preset"], preset().preset)}
                />
              )}
            </Each>
          </Choose>
          <If when={changed().length > 0}>
            <View class="flex-row items-center gap-3">
              <Text class="flex-1 text-note text-muted-foreground">
                {t("Your own, whichever you take: %{changed}.", { changed: listed(changed().map(called)) })}
              </Text>
              <Button size="sm" variant="ghost" icon="restart" onPress={drop}>{t("Use the preset's")}</Button>
            </View>
          </If>
        </View>
      </Section>
      <Section title={t("Colors")}>
        <View class="gap-3">
          {color("accent", t("Buttons, and what is chosen in the menus."))}
          {color("dialogue_bg", t("It may let some of the picture through."), true)}
          {color("dialogue_text", t("What is said, and what can be chosen."))}
          <If when={hard()}>
            {(where) => (
              <View role="alert" class="flex-row items-start gap-2 rounded-(--radius-card) bg-warning/10 px-3 py-2.5">
                <Icon name="warning" size="sm" class="mt-0.5 tint-warning" />
                <Text class="flex-1 text-note text-foreground">{t(HARD[where()])}</Text>
              </View>
            )}
          </If>
          {color("nameplate_bg", t("Behind a name that has no color of its own."))}
          {row(
            "read_text",
            <ColorInput
              label={t("Text read before")}
              swatches={colorsOf(studio.snapshot())}
              value={look().read_text ?? look().dialogue_text}
              onInput={(value) => trial({ read_text: value })}
              onChange={(value, theirs) => set("read_text", value, theirs)}
            />,
            t("Lines the player knows already, and options they chose. As any other text until it has a color."),
          )}
        </View>
      </Section>
      <Section title={t("Shape")}>
        <View class="gap-1.5">
          {row(
            "radius_px",
            <Slider
              label={t("Corners")}
              min={0}
              max={32}
              format={(value) => `${value} px`}
              value={look().radius_px}
              onInput={(radius_px) => trial({ radius_px })}
              onChange={(value, theirs) => set("radius_px", value, theirs)}
            />,
          )}
          {row(
            "backdrop_blur_px",
            <Slider
              label={t("Blur behind")}
              min={0}
              max={40}
              format={(value) => `${value} px`}
              value={look().backdrop_blur_px}
              onChange={(value, theirs) => set("backdrop_blur_px", value, theirs)}
            />,
          )}
        </View>
      </Section>
      <Section
        title={t("Dialogue box")}
        hint={
          studio.snapshot().ui_parts.dialogue
            ? t("The game draws its own with %{dialogue}. The stage here shows the player's.", { dialogue: studio.snapshot().ui_parts.dialogue! })
            : undefined
        }
      >
        <View class="gap-1.5">
          <If
            when={look().layout.dialogue === undefined}
            else={
              <Field layout="row" label={t("Place")}>
                <View class="flex-row items-center gap-3">
                  <Text class="shrink text-body text-muted-foreground">{t("Put there by hand")}</Text>
                  <Button size="sm" onPress={() => studio.lookPart.set("screens")}>{t("Arrange the screens")}</Button>
                </View>
              </Field>
            }
          >
          {row(
            "dialogue_position",
            <View class="flex-row">
              <Tabs
                label={t("Place of the box")}
                items={told(HEIGHTS)}
                value={look().dialogue_position}
                onChange={(value) => set("dialogue_position", value)}
              />
            </View>,
          )}
          {row(
            "dialogue_width_px",
            <Slider
              label={t("Width of the box")}
              min={400}
              max={1280}
              step={20}
              format={(value) => `${value} pt`}
              value={look().dialogue_width_px}
              onChange={(value, theirs) => set("dialogue_width_px", value, theirs)}
            />,
            t("At most, in a window that is 1280 wide."),
          )}
          </If>
          {row(
            "dialogue_lines",
            <Slider
              label={t("Lines of the box")}
              min={1}
              max={8}
              format={(value) => `${value}`}
              value={look().dialogue_lines}
              onChange={(value, theirs) => set("dialogue_lines", value, theirs)}
            />,
            t("It has room for as many, and grows with more."),
          )}
          {row(
            "face_side",
            <View class="flex-row">
              <Tabs
                label={t("Side of the face")}
                items={told(SIDES)}
                value={look().face_side}
                onChange={(value) => set("face_side", value)}
              />
            </View>,
            t("Of who speaks, for characters whose card has a face."),
          )}
          {row(
            "face_size_px",
            <Slider
              label={t("Size of the face")}
              min={32}
              max={480}
              step={4}
              format={(value) => `${value} pt`}
              value={look().face_size_px}
              onChange={(value, theirs) => set("face_size_px", value, theirs)}
            />,
          )}
        </View>
      </Section>
      <Section title={t("Pictures for boxes")} hint={t("Drawn by your artist, in place of the plain ones. The corners keep their shape while the rest is stretched.")}>
        <View class="gap-4">
          <Each of={told(BOXES)} key={({ name }) => name}>
            {(box) => <Box studio={studio} name={box().name} title={box().title} />}
          </Each>
        </View>
      </Section>
      <Section title={t("Menus")} hint={t("The pages for saves, settings and the gallery, and the title screen without a picture.")}>
        <View class="flex-row flex-wrap items-start gap-6">
          <View class="min-w-80 flex-1 gap-2.5">{MENU.map(menuColor)}</View>
          <Sample colors={menus()} radius={look().radius_px} />
        </View>
      </Section>
      <Section title={t("Text")}>
        <View class="gap-2.5">
          {font("font_family", t("A font file of the game, one of the three, or a family the player's computer has."))}
          {font("title_font_family", t("The game's title, and what heads a page."))}
          {row(
            "dialogue_font_size",
            <Slider
              label={t("Text size")}
              min={14}
              max={40}
              format={(value) => `${value} pt`}
              value={look().dialogue_font_size}
              onChange={(value, theirs) => set("dialogue_font_size", value, theirs)}
            />,
          )}
          {row(
            "line_height",
            <Slider
              label={t("Line height")}
              min={1}
              max={2.4}
              step={0.05}
              format={(value) => `×${value.toFixed(2)}`}
              value={look().line_height}
              onChange={(value, theirs) => set("line_height", Math.round(value * 100) / 100, theirs)}
            />,
          )}
        </View>
      </Section>
      <Edges studio={studio} ink={textOn(look().dialogue_text)} />
      <ScriptFonts studio={studio} fonts={fonts()} />
      <ReaderFonts studio={studio} fonts={fonts()} />
      <InterfaceSounds studio={studio} />
    </Sheet>
  );
}

type BoxName = Exclude<keyof Boxes, "logo">;

const BOXES: { name: BoxName; title: string }[] = [
  { name: "dialogue", title: w("Dialogue box") },
  { name: "nameplate", title: w("Nameplate") },
  { name: "choice", title: w("Choices") },
  { name: "button", title: w("Buttons of the title screen") },
];

/** How wide an edge is shown at most, until somebody says otherwise. */
const EDGE = 32;

/** The picture one of the boxes is drawn with, and how much of its edges keeps its shape. */
export function Box(props: { studio: Studio; name: BoxName; title: string }): JSX.Element {
  const { studio, name, title } = props;
  const box = () => studio.snapshot().theme.boxes?.[name];
  const file = () => studio.snapshot().look.boxes[name]?.image;
  const key = () => studio.snapshot().assets.find((asset) => asset.file === file())?.key ?? box()?.image ?? null;
  const set = (next: BoxImage | null) => studio.setTheme(["boxes", name], next && { ...next });
  const choose = async (image: string | null) => {
    if (image === null) return;
    const now = box();
    if (now !== undefined) return set({ ...now, image });
    set({ image, slice_px: 0 });
    // A quarter of it is a likely edge.
    const shown = file();
    const size = shown === undefined ? null : await Image.getSize(studio.url(shown)).catch(() => null);
    if (size === null || box()?.image !== image) return;
    const slice_px = Math.round(Math.min(size.width, size.height) / 4);
    set({ image, slice_px, ...(slice_px > EDGE ? { edge_px: EDGE } : {}) });
  };
  const pixels = (value: number) => `${value} px`;
  return (
    <View class="gap-1.5" role="group" accessibilityLabel={title}>
      <Field layout="row" label={title}>
        <View class="flex-row items-center gap-1">
          <View class="min-w-0 flex-1">
            <AssetSelect studio={studio} label={title} kind="ui" value={key()} placeholder={t("Plain")} onChange={(image) => void choose(image)} />
          </View>
          <View class={box() ? "" : "invisible"}>
            <IconButton size="sm" icon="restart" label={t("%{title}: plain again", { title })} disabled={!box()} onPress={() => set(null)} />
          </View>
        </View>
      </Field>
      <If when={box()}>
        {(now) => (
          <>
            <Field layout="row" label={t("Edge of the picture")} hint={t("As much of each side is not stretched.")}>
              <View class="pr-8">
                <Slider
                  label={t("%{title}, edge of the picture", { title })}
                  min={0}
                  max={256}
                  format={pixels}
                  value={now().slice_px}
                  onChange={(slice_px) => set({ ...now(), slice_px })}
                />
              </View>
            </Field>
            <Field layout="row" label={t("Shown as wide as")}>
              <View class="pr-8">
                <Slider
                  label={t("%{title}, width of the edge", { title })}
                  min={0}
                  max={128}
                  format={pixels}
                  value={now().edge_px ?? now().slice_px}
                  onChange={(edge_px) => set({ ...now(), edge_px })}
                />
              </View>
            </Field>
          </>
        )}
      </If>
    </View>
  );
}

/** A page of the menus, small: a panel with a save, and the button that is chosen. */
function Sample(props: { colors: { [token: string]: string }; radius: number }): JSX.Element {
  const color = (token: string) => props.colors[token]!;
  const corner = () => Math.min(props.radius / 2, 8);
  return (
    <View
      testID="menus"
      role="image"
      accessibilityLabel={t("The menus in these colors")}
      class="w-60 gap-3 rounded-(--radius-card) border border-border p-4"
      style={{ backgroundColor: color("background") }}
    >
      <Text class="text-lead font-semibold" style={{ color: color("foreground") }}>{t("Load")}</Text>
      <View class="gap-1 border p-3" style={{ backgroundColor: color("card"), borderColor: color("border"), borderRadius: corner() }}>
        <Text class="text-note font-medium" style={{ color: color("card-foreground") }}>{t("The first evening")}</Text>
        <Text class="text-note" style={{ color: color("muted-foreground") }}>{t("Yesterday, 21:40")}</Text>
      </View>
      <View class="flex-row gap-2">
        <View class="flex-1 items-center py-1.5" style={{ backgroundColor: color("primary"), borderRadius: corner() }}>
          <Text class="text-note font-medium" style={{ color: color("primary-foreground") }}>{t("Saves")}</Text>
        </View>
        <View class="flex-1 items-center py-1.5" style={{ backgroundColor: color("muted"), borderRadius: corner() }}>
          <Text class="text-note font-medium" style={{ color: color("muted-foreground") }}>{t("Settings")}</Text>
        </View>
      </View>
    </View>
  );
}

interface PresetProps {
  studio: Studio;
  rehearsal: Rehearsal;
  look: ThemeInfo;
  chosen: boolean;
  onChoose: () => void;
}

/** The picture that presets are shown on: the one on the stage, or else another of the game's. */
export function pictureOf(studio: Studio): string | null {
  const now = studio.hand.scenery();
  const shown = now === null ? undefined : lookOf(studio, { kind: now.kind, key: now.key }).layers[0];
  if (shown !== undefined) return shown.url;
  const { assets } = studio.snapshot();
  const file = assets.find(({ kind, key }) => kind === "bg" && key === "title") ?? assets.find(({ kind }) => kind === "bg" || kind === "cg");
  return file === undefined ? null : studio.url(file.file);
}

/** The line on the stage in the look of a preset. Its colors are the game's data, not Studio's. */
function Preset(props: PresetProps): JSX.Element {
  const { studio } = props;
  const title = () => t(TITLES[props.look.preset] ?? props.look.preset);
  const line = () => {
    const beat = props.rehearsal.player()?.view()?.beat;
    return beat?.type === "line" ? { name: beat.speaker?.name ?? null, words: plain(beat.runs) } : { name: t("Name"), words: t("What somebody says stands here.") };
  };
  const colors = () => gameTheme(props.look).cssVars!.light as { [token: string]: string };
  return (
    <Choice label={title()} chosen={props.chosen} onChoose={props.onChoose} class="gap-1.5 p-1.5 pb-2">
      <View
        class={`h-34 justify-end overflow-hidden rounded-(--radius-control) p-2 ${storyFont(studio.snapshot().look)}`}
        style={{ backgroundColor: colors()["stage"] }}
      >
        <If when={pictureOf(studio)}>{(picture) => <Image src={picture()} class="absolute inset-0 object-cover" />}</If>
        <Menu colors={colors()} radius={props.look.radius_px} />
        <If when={line().name}>
          {(name) => (
            <View
              class="z-1 -mb-1.5 ml-2 max-w-32 self-start px-2 py-0.5"
              style={{ backgroundColor: props.look.nameplate_bg, borderRadius: Math.min(props.look.radius_px / 2, 8) }}
            >
              <Text class="truncate text-note font-semibold" style={{ color: textOn(props.look.nameplate_bg) }}>{name()}</Text>
            </View>
          )}
        </If>
        <View
          class="h-14 justify-center px-3"
          style={{
            backgroundColor: props.look.dialogue_bg,
            borderRadius: Math.min(props.look.radius_px * 0.75, 12),
            backdropFilter: props.look.backdrop_blur_px > 0 ? "blur(6px)" : "none",
          }}
        >
          <Text class="line-clamp-2 text-note" style={{ color: props.look.dialogue_text }}>{line().words}</Text>
        </View>
      </View>
      <ChoiceTitle chosen={props.chosen} class="px-1 text-note">{title()}</ChoiceTitle>
    </Choice>
  );
}

/** What the menus of a preset are like, at a glance: their ground, their text and their main button. */
function Menu(props: { colors: { [token: string]: string }; radius: number }): JSX.Element {
  const bar = (width: string) => <View class={`h-1 rounded-full ${width}`} style={{ backgroundColor: props.colors["foreground"] }} />;
  return (
    <View
      class="absolute top-2 right-2 gap-1.5 border p-2"
      style={{ backgroundColor: props.colors["background"], borderColor: props.colors["border"], borderRadius: Math.min(props.radius / 2, 8) }}
    >
      {bar("w-10")}
      {bar("w-7")}
      <View class="h-2.5 w-10" style={{ backgroundColor: props.colors["primary"], borderRadius: Math.min(props.radius / 4, 5) }} />
    </View>
  );
}
