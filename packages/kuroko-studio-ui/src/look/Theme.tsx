import { Image, type JSX, Text, View } from "nsh";
import { StudioProject } from "kuroko/studio";
import { gameTheme, plain, textOn } from "kuroko-player-ui";

import { lookOf } from "../library/items";
import type { ThemeInfo } from "../native/types";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { storyFont, wear } from "../theme";
import { Button, Choice, Choose, ColorInput, Field, Icon, IconButton, say, Section, Sheet, Slider, Suggest } from "../ui";
import { colorsOf, hardToRead } from "./colors";

const PRESETS = StudioProject.presets() as ThemeInfo[];
const TITLES: { [preset: string]: string } = {
  "glass-light": "Glass",
  "noir-suspense": "Noir",
  "paper-novel": "Paper",
  "cyber-neon": "Neon",
};
const FONTS = [
  { value: "sans", title: "Sans serif" },
  { value: "serif", title: "Serif" },
  { value: "mono", title: "Monospace" },
];

/** What a game can have otherwise than its preset: where `theme.json` keeps it, and what it is called. */
const VALUES = {
  accent: { section: "tokens", title: "Accent" },
  dialogue_bg: { section: "tokens", title: "Dialogue box" },
  dialogue_text: { section: "tokens", title: "Dialogue text" },
  nameplate_bg: { section: "tokens", title: "Nameplate" },
  radius_px: { section: "tokens", title: "Corners" },
  backdrop_blur_px: { section: "tokens", title: "Blur behind" },
  font_family: { section: "typography", title: "Font" },
  dialogue_font_size: { section: "typography", title: "Size" },
  line_height: { section: "typography", title: "Line height" },
} as const;
type Name = keyof typeof VALUES;
type Color = "accent" | "dialogue_bg" | "dialogue_text" | "nameplate_bg";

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
  const set = (name: Name, value: string | number | null) => studio.setTheme([VALUES[name].section, name], value);
  /** Shows a value before it is chosen. */
  const trial = (change: Partial<ThemeInfo>) => wear({ ...look(), ...change });
  const own = (name: Name) => look()[name] !== preset()[name];
  const changed = () => (Object.keys(VALUES) as Name[]).filter(own);
  const drop = () => {
    const { tokens, typography } = theme();
    studio.setTheme(["tokens"], null);
    studio.setTheme(["typography"], null);
    say({
      title: "Everything is as the preset has it",
      action: {
        label: "Put mine back",
        run: () => {
          studio.setTheme(["tokens"], tokens);
          studio.setTheme(["typography"], typography);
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
  const hard = () => hardToRead(look().dialogue_text, look().dialogue_bg);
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
                {`Your own, whichever you take: ${changed().map((name) => VALUES[name].title.toLowerCase()).join(", ")}.`}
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
      <Section title="Text">
        <View class="gap-2.5">
          {row(
            "font_family",
            <Suggest label="Font" options={FONTS} value={look().font_family} onChange={(value) => set("font_family", value || null)} />,
            "A family the player's computer has, or one of the three.",
          )}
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
    </Sheet>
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
