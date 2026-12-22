import { type JSX, Scroll, Text, View } from "nsh";
import { Button as Base } from "nsh/base";
import { StudioProject } from "kuroko/studio";
import { textOn } from "kuroko-player-ui";

import type { GameTheme, ThemeInfo } from "../native/types";
import type { Studio } from "../studio";
import { wear } from "../theme";
import { Button, ColorInput, Field, IconButton, RING, Section, Slider, Suggest } from "../ui";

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

type Token = keyof GameTheme["tokens"];
type Typography = keyof GameTheme["typography"];

/** How the game's words and boxes look. The stage beside it shows every change. */
export function Theme(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const theme = () => studio.snapshot().theme;
  const look = () => studio.snapshot().look;
  const token = (name: Token, value: string | number | null) => studio.setTheme(["tokens", name], value);
  const type = (name: Typography, value: string | number | null) => studio.setTheme(["typography", name], value);
  /** Shows a value before it is chosen. */
  const trial = (change: Partial<ThemeInfo>) => wear({ ...look(), ...change });
  const own = () => Object.keys(theme().tokens).length + Object.keys(theme().typography).length;
  const back = (section: "tokens" | "typography", name: string) => (
    <IconButton size="sm" icon="restart" label="Back to the preset's" onPress={() => studio.setTheme([section, name], null)} />
  );
  const color = (label: string, name: "accent" | "dialogue_bg" | "dialogue_text" | "nameplate_bg", alpha = false) => (
    <Field layout="row" label={label}>
      <View class="flex-row items-center gap-1">
        <View class="flex-1">
          <ColorInput
            label={label}
            alpha={alpha}
            value={look()[name]}
            onInput={(value) => trial({ [name]: value })}
            onChange={(value) => token(name, value)}
          />
        </View>
        <If when={theme().tokens[name] !== undefined}>{back("tokens", name)}</If>
      </View>
    </Field>
  );
  return (
    <Scroll class="flex-1">
      <View class="gap-7 px-4 py-4">
        <Section
          title="Preset"
          hint="Everything below starts from it."
          actions={
            own() > 0 ? (
              <Button
                size="sm"
                variant="ghost"
                onPress={() => {
                  studio.setTheme(["tokens"], null);
                  studio.setTheme(["typography"], null);
                }}
              >
                Drop my own values
              </Button>
            ) : undefined
          }
        >
          <View role="radiogroup" accessibilityLabel="Preset" class="flex-row flex-wrap gap-2">
            <Each of={PRESETS} key={(preset) => preset.preset}>
              {(preset) => (
                <Preset
                  look={preset()}
                  chosen={look().preset === preset().preset}
                  onPress={() => studio.setTheme(["preset"], preset().preset)}
                />
              )}
            </Each>
          </View>
        </Section>
        <Section title="Colors">
          <View class="gap-2.5">
            {color("Accent", "accent")}
            {color("Dialogue box", "dialogue_bg", true)}
            {color("Dialogue text", "dialogue_text")}
            {color("Nameplate", "nameplate_bg")}
          </View>
        </Section>
        <Section title="Shape">
          <View class="gap-1.5">
            <Field layout="row" label="Corners">
              <Slider
                label="Corners"
                min={0}
                max={32}
                format={(value) => `${value} px`}
                value={look().radius_px}
                onInput={(radius_px) => trial({ radius_px })}
                onChange={(value) => token("radius_px", value)}
              />
            </Field>
            <Field layout="row" label="Blur behind">
              <Slider
                label="Blur behind"
                min={0}
                max={40}
                format={(value) => `${value} px`}
                value={look().backdrop_blur_px}
                onChange={(value) => token("backdrop_blur_px", value)}
              />
            </Field>
          </View>
        </Section>
        <Section title="Text">
          <View class="gap-2.5">
            <Field layout="row" label="Font" hint="A family the player's computer has, or one of the three.">
              <Suggest label="Font" options={FONTS} value={look().font_family} onChange={(value) => type("font_family", value || null)} />
            </Field>
            <Field layout="row" label="Size">
              <Slider
                label="Text size"
                min={14}
                max={40}
                format={(value) => `${value} pt`}
                value={look().dialogue_font_size}
                onChange={(value) => type("dialogue_font_size", value)}
              />
            </Field>
            <Field layout="row" label="Line height">
              <Slider
                label="Line height"
                min={1}
                max={2.4}
                step={0.05}
                format={(value) => `×${value.toFixed(2)}`}
                value={look().line_height}
                onChange={(value) => type("line_height", Math.round(value * 100) / 100)}
              />
            </Field>
          </View>
        </Section>
      </View>
    </Scroll>
  );
}

/** A dialogue box in the look of a preset. Its colors are the game's data, not Studio's. */
function Preset(props: { look: ThemeInfo; chosen: boolean; onPress: () => void }): JSX.Element {
  return (
    <Base
      role="radio"
      accessibilityLabel={TITLES[props.look.preset] ?? props.look.preset}
      accessibilityState={{ checked: props.chosen }}
      onPress={props.onPress}
      class={`w-38 grow gap-2 rounded-(--radius-card) border p-2 transition-colors duration-120 ${props.chosen ? "border-accent bg-chosen" : "border-border bg-card hover:bg-muted active:bg-press"} ${RING}`}
    >
      <View class="h-18 justify-end rounded-(--radius-control) bg-stage p-1.5">
        <View
          class="z-1 mb-[-5px] ml-2 self-start px-1.5 py-0.5"
          style={{ backgroundColor: props.look.nameplate_bg, borderRadius: Math.min(props.look.radius_px / 3, 6) }}
        >
          <Text class="text-[9px] font-semibold" style={{ color: textOn(props.look.nameplate_bg) }}>Name</Text>
        </View>
        <View
          class="h-9 justify-center gap-1 px-2.5"
          style={{ backgroundColor: props.look.dialogue_bg, borderRadius: Math.min(props.look.radius_px / 2, 8) }}
        >
          <View class="h-1 w-4/5 rounded-full opacity-80" style={{ backgroundColor: props.look.dialogue_text }} />
          <View class="h-1 w-1/2 rounded-full opacity-80" style={{ backgroundColor: props.look.dialogue_text }} />
        </View>
      </View>
      <Text class={`px-0.5 text-xs text-foreground ${props.chosen ? "font-semibold" : "font-medium"}`}>
        {TITLES[props.look.preset] ?? props.look.preset}
      </Text>
    </Base>
  );
}
