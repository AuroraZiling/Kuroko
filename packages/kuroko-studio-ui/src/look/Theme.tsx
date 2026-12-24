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
import { colorsOf, hardToRead } from "./colors";
import { Edges, InterfaceSounds, ReaderFonts, ScriptFonts } from "./Words";

const PRESETS = StudioProject.presets() as ThemeInfo[];
const TITLES: { [preset: string]: string } = {
  "glass-light": "Glass",
  "noir-suspense": "Noir",
  "paper-novel": "Paper",
  "cyber-neon": "Neon",
};
const FONTS: Option[] = [
  { value: "sans", title: "Sans serif" },
  { value: "serif", title: "Serif" },
  { value: "mono", title: "Monospace" },
];

/** What a game can have otherwise than its preset: where `theme.json` keeps it, and what it is called. */
const VALUES = {
  accent: { path: ["tokens", "accent"], title: "Accent" },
  dialogue_bg: { path: ["tokens", "dialogue_bg"], title: "Dialogue box" },
  dialogue_text: { path: ["tokens", "dialogue_text"], title: "Dialogue text" },
  nameplate_bg: { path: ["tokens", "nameplate_bg"], title: "Nameplate" },
  read_text: { path: ["tokens", "read_text"], title: "Text read before" },
  radius_px: { path: ["tokens", "radius_px"], title: "Corners" },
  backdrop_blur_px: { path: ["tokens", "backdrop_blur_px"], title: "Blur behind" },
  font_family: { path: ["typography", "font_family"], title: "Font" },
  title_font_family: { path: ["typography", "title_font_family"], title: "Headings" },
  dialogue_font_size: { path: ["typography", "dialogue_font_size"], title: "Size" },
  line_height: { path: ["typography", "line_height"], title: "Line height" },
  reader_fonts: { path: ["typography", "reader_fonts"], title: "Fonts for the player" },
  outline: { path: ["typography", "outline"], title: "Outline" },
  shadow: { path: ["typography", "shadow"], title: "Shadow" },
  glow: { path: ["typography", "glow"], title: "Shadow" },
  dialogue_position: { path: ["dialogue", "position"], title: "Place" },
  dialogue_width_px: { path: ["dialogue", "width_px"], title: "Width" },
  dialogue_lines: { path: ["dialogue", "lines"], title: "Lines" },
  face_side: { path: ["dialogue", "face", "side"], title: "Side of the face" },
  face_size_px: { path: ["dialogue", "face", "size_px"], title: "Size of the face" },
  menu_background: { path: ["menu", "background"], title: "Background" },
  menu_foreground: { path: ["menu", "foreground"], title: "Text" },
  menu_card: { path: ["menu", "card"], title: "Panels" },
  menu_muted: { path: ["menu", "muted"], title: "Quiet areas" },
  menu_muted_foreground: { path: ["menu", "muted_foreground"], title: "Quiet text" },
  menu_border: { path: ["menu", "border"], title: "Lines between" },
} as const;
type Name = keyof typeof VALUES;
/** The parts of `theme.json` that all of them are in. */
const PARTS = ["tokens", "typography", "dialogue", "menu"] as const;
/** The colors of the menus, by what the theme calls each. */
const MENU: { name: Extract<Name, `menu_${string}`>; hint: string }[] = [
  { name: "menu_background", hint: "The others follow from it, until they have a color of their own." },
  { name: "menu_foreground", hint: "What stands on it." },
  { name: "menu_card", hint: "Behind saves and settings." },
  { name: "menu_muted", hint: "What is not chosen." },
  { name: "menu_muted_foreground", hint: "Dates, and what explains something." },
  { name: "menu_border", hint: "" },
];
const HEIGHTS = [
  { value: "top", label: "Top" },
  { value: "center", label: "Middle" },
  { value: "bottom", label: "Bottom" },
] as const;
const SIDES = [
  { value: "left", label: "Left" },
  { value: "right", label: "Right" },
] as const;
type Color = "accent" | "dialogue_bg" | "dialogue_text" | "nameplate_bg";

/** What a value is called among all of them. */
const called = (name: Name): string => {
  const [part] = VALUES[name].path;
  const title = VALUES[name].title.toLowerCase();
  return part === "menu" ? `${title} of the menus` : part === "dialogue" ? `${title} of the box` : title;
};

const HARD = {
  bright: "On a bright picture the text is hard to read. Let less of it through the box, or change the text.",
  dark: "On a dark picture the text is hard to read. Let less of it through the box, or change the text.",
  any: "The text is hard to read on this box. Take colors that are further apart.",
} as const;

/** How the game's words, boxes and menus look. The stage beside it shows every change. */
export function Theme(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const theme = () => studio.snapshot().theme;
  const look = () => studio.snapshot().look;
  const preset = () => PRESETS.find(({ preset }) => preset === look().preset) ?? PRESETS[0]!;
  const set = (name: Name, value: Json) => studio.setTheme(VALUES[name].path, value);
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
      title: "Everything is as the preset has it",
      action: {
        label: "Put mine back",
        run: () => {
          for (const part of mine) studio.setTheme([part], before[part] as Json);
        },
      },
    });
  };
  const row = (name: Name, control: JSX.Element, hint?: string) => (
    <Field layout="row" label={VALUES[name].title} hint={hint}>
      <View class="flex-row items-center gap-1">
        <View class="min-w-0 flex-1">{control}</View>
        {/* Its place stays free: the controls keep their width. */}
        <View class={own(name) ? "" : "invisible"}>
          <IconButton
            size="sm"
            icon="restart"
            label={`${VALUES[name].title}: as the preset has it`}
            disabled={!own(name)}
            onPress={() => set(name, null)}
          />
        </View>
      </View>
    </Field>
  );
  const color = (name: Color, hint: string, alpha = false) =>
    row(
      name,
      <ColorInput
        label={VALUES[name].title}
        alpha={alpha}
        swatches={colorsOf(studio.snapshot())}
        value={look()[name]}
        onInput={(value) => trial({ [name]: value })}
        onChange={(value) => set(name, value)}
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
        label={`Menus, ${VALUES[name].title.toLowerCase()}`}
        swatches={colorsOf(studio.snapshot())}
        value={menus()[key.replaceAll("_", "-")]!}
        onInput={(value) => moving.set({ [key]: value })}
        onChange={(value) => {
          moving.set({});
          set(name, value);
        }}
      />,
      hint || undefined,
    );
  };
  const fonts = (): Option[] => [
    ...FONTS,
    ...studio.snapshot().assets.filter(({ kind }) => kind === "font").map(({ file, key }) => ({ value: file, title: key, group: "In the game" })),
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
        <Suggest class="flex-1" label={VALUES[name].title} options={fonts()} value={look()[name]} onChange={(value) => set(name, value || null)} />
        <IconButton icon="export" label={`Import a font file for ${VALUES[name].title.toLowerCase()}`} onPress={() => void bringFont(name)} />
      </View>,
      hint,
    );
  return (
    <Sheet>
      <Section title="Preset" hint="The box, its shape and the colors of the menus. Everything below starts from it.">
        <View class="@container gap-3">
          <Choose label="Preset" class="grid grid-cols-2 gap-3 @min-[620px]:grid-cols-4">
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
                {`Your own, whichever you take: ${changed().map(called).join(", ")}.`}
              </Text>
              <Button size="sm" variant="ghost" icon="restart" onPress={drop}>Use the preset's</Button>
            </View>
          </If>
        </View>
      </Section>
      <Section title="Colors">
        <View class="gap-3">
          {color("accent", "Buttons, and what is chosen in the menus.")}
          {color("dialogue_bg", "It may let some of the picture through.", true)}
          {color("dialogue_text", "What is said, and what can be chosen.")}
          <If when={hard()}>
            {(where) => (
              <View role="alert" class="flex-row items-start gap-2 rounded-(--radius-card) bg-warning/10 px-3 py-2.5">
                <Icon name="warning" size="sm" class="mt-0.5 tint-warning" />
                <Text class="flex-1 text-note text-foreground">{HARD[where()]}</Text>
              </View>
            )}
          </If>
          {color("nameplate_bg", "Behind a name that has no color of its own.")}
          {row(
            "read_text",
            <ColorInput
              label="Text read before"
              swatches={colorsOf(studio.snapshot())}
              value={look().read_text ?? look().dialogue_text}
              onInput={(value) => trial({ read_text: value })}
              onChange={(value) => set("read_text", value)}
            />,
            "Lines the player knows already, and options they chose. As any other text until it has a color.",
          )}
        </View>
      </Section>
      <Section title="Shape">
        <View class="gap-1.5">
          {row(
            "radius_px",
            <Slider
              label="Corners"
              min={0}
              max={32}
              format={(value) => `${value} px`}
              value={look().radius_px}
              onInput={(radius_px) => trial({ radius_px })}
              onChange={(value) => set("radius_px", value)}
            />,
          )}
          {row(
            "backdrop_blur_px",
            <Slider
              label="Blur behind"
              min={0}
              max={40}
              format={(value) => `${value} px`}
              value={look().backdrop_blur_px}
              onChange={(value) => set("backdrop_blur_px", value)}
            />,
          )}
        </View>
      </Section>
      <Section
        title="Dialogue box"
        hint={
          studio.snapshot().ui_parts.dialogue
            ? `The game draws its own with ${studio.snapshot().ui_parts.dialogue}. The stage here shows the player's.`
            : undefined
        }
      >
        <View class="gap-1.5">
          {row(
            "dialogue_position",
            <View class="flex-row">
              <Tabs
                label="Place of the box"
                items={HEIGHTS}
                value={look().dialogue_position}
                onChange={(value) => set("dialogue_position", value)}
              />
            </View>,
          )}
          {row(
            "dialogue_width_px",
            <Slider
              label="Width of the box"
              min={400}
              max={1280}
              step={20}
              format={(value) => `${value} pt`}
              value={look().dialogue_width_px}
              onChange={(value) => set("dialogue_width_px", value)}
            />,
            "At most, in a window that is 1280 wide.",
          )}
          {row(
            "dialogue_lines",
            <Slider
              label="Lines of the box"
              min={1}
              max={8}
              format={(value) => `${value}`}
              value={look().dialogue_lines}
              onChange={(value) => set("dialogue_lines", value)}
            />,
            "It has room for as many, and grows with more.",
          )}
          {row(
            "face_side",
            <View class="flex-row">
              <Tabs
                label="Side of the face"
                items={SIDES}
                value={look().face_side}
                onChange={(value) => set("face_side", value)}
              />
            </View>,
            "Of who speaks, for characters whose card has a face.",
          )}
          {row(
            "face_size_px",
            <Slider
              label="Size of the face"
              min={32}
              max={480}
              step={4}
              format={(value) => `${value} pt`}
              value={look().face_size_px}
              onChange={(value) => set("face_size_px", value)}
            />,
          )}
        </View>
      </Section>
      <Section title="Pictures for boxes" hint="Drawn by your artist, in place of the plain ones. The corners keep their shape while the rest is stretched.">
        <View class="gap-4">
          <Each of={BOXES} key={({ name }) => name}>
            {(box) => <Box studio={studio} name={box().name} title={box().title} />}
          </Each>
        </View>
      </Section>
      <Section title="Menus" hint="The pages for saves, settings and the gallery, and the title screen without a picture.">
        <View class="flex-row flex-wrap items-start gap-6">
          <View class="min-w-80 flex-1 gap-2.5">{MENU.map(menuColor)}</View>
          <Sample colors={menus()} radius={look().radius_px} />
        </View>
      </Section>
      <Section title="Text">
        <View class="gap-2.5">
          {font("font_family", "A font file of the game, one of the three, or a family the player's computer has.")}
          {font("title_font_family", "The game's title, and what heads a page.")}
          {row(
            "dialogue_font_size",
            <Slider
              label="Text size"
              min={14}
              max={40}
              format={(value) => `${value} pt`}
              value={look().dialogue_font_size}
              onChange={(value) => set("dialogue_font_size", value)}
            />,
          )}
          {row(
            "line_height",
            <Slider
              label="Line height"
              min={1}
              max={2.4}
              step={0.05}
              format={(value) => `×${value.toFixed(2)}`}
              value={look().line_height}
              onChange={(value) => set("line_height", Math.round(value * 100) / 100)}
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

const BOXES: { name: Exclude<keyof Boxes, "logo">; title: string }[] = [
  { name: "dialogue", title: "Dialogue box" },
  { name: "nameplate", title: "Nameplate" },
  { name: "choice", title: "Choices" },
];

/** How wide an edge is shown at most, until somebody says otherwise. */
const EDGE = 32;

/** The picture one of the boxes is drawn with, and how much of its edges keeps its shape. */
function Box(props: { studio: Studio; name: Exclude<keyof Boxes, "logo">; title: string }): JSX.Element {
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
            <AssetSelect studio={studio} label={title} kind="ui" value={key()} placeholder="Plain" onChange={(image) => void choose(image)} />
          </View>
          <View class={box() ? "" : "invisible"}>
            <IconButton size="sm" icon="restart" label={`${title}: plain again`} disabled={!box()} onPress={() => set(null)} />
          </View>
        </View>
      </Field>
      <If when={box()}>
        {(now) => (
          <>
            <Field layout="row" label="Edge of the picture" hint="As much of each side is not stretched.">
              <View class="pr-8">
                <Slider
                  label={`${title}, edge of the picture`}
                  min={0}
                  max={256}
                  format={pixels}
                  value={now().slice_px}
                  onChange={(slice_px) => set({ ...now(), slice_px })}
                />
              </View>
            </Field>
            <Field layout="row" label="Shown as wide as">
              <View class="pr-8">
                <Slider
                  label={`${title}, width of the edge`}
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
      accessibilityLabel="The menus in these colors"
      class="w-60 gap-3 rounded-(--radius-card) border border-border p-4"
      style={{ backgroundColor: color("background") }}
    >
      <Text class="text-lead font-semibold" style={{ color: color("foreground") }}>Load</Text>
      <View class="gap-1 border p-3" style={{ backgroundColor: color("card"), borderColor: color("border"), borderRadius: corner() }}>
        <Text class="text-note font-medium" style={{ color: color("card-foreground") }}>The first evening</Text>
        <Text class="text-note" style={{ color: color("muted-foreground") }}>Yesterday, 21:40</Text>
      </View>
      <View class="flex-row gap-2">
        <View class="flex-1 items-center py-1.5" style={{ backgroundColor: color("primary"), borderRadius: corner() }}>
          <Text class="text-note font-medium" style={{ color: color("primary-foreground") }}>Saves</Text>
        </View>
        <View class="flex-1 items-center py-1.5" style={{ backgroundColor: color("muted"), borderRadius: corner() }}>
          <Text class="text-note font-medium" style={{ color: color("muted-foreground") }}>Settings</Text>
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
  if (shown !== undefined) return shown;
  const { assets } = studio.snapshot();
  const file = assets.find(({ kind, key }) => kind === "bg" && key === "title") ?? assets.find(({ kind }) => kind === "bg" || kind === "cg");
  return file === undefined ? null : studio.url(file.file);
}

/** The line on the stage in the look of a preset. Its colors are the game's data, not Studio's. */
function Preset(props: PresetProps): JSX.Element {
  const { studio } = props;
  const title = () => TITLES[props.look.preset] ?? props.look.preset;
  const line = () => {
    const beat = props.rehearsal.player()?.view()?.beat;
    return beat?.type === "line" ? { name: beat.speaker?.name ?? null, words: plain(beat.runs) } : { name: "Name", words: "What somebody says stands here." };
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
      <View class="flex-row items-center gap-1.5 px-1">
        <Text class={`flex-1 text-note text-foreground ${props.chosen ? "font-semibold" : "font-medium"}`}>{title()}</Text>
        <If when={props.chosen}>
          <Icon name="check" size="sm" class="tint-accent" />
        </If>
      </View>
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
