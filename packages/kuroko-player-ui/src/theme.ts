// From a game's `theme.json` to the tokens every class and component uses,
// and the interface's motion. DESIGN.md says what each is for.

import type { Theme } from "nsh";

import { familyOf } from "./fonts";
import type { ThemeInfo } from "./runtime/protocol";

/** Durations in milliseconds, and distances. */
export const motion = {
  fast: 120,
  base: 200,
  slow: 320,
  /** The spring of choices and dialogs. */
  settle: { stiffness: 320, damping: 30 },
  /** Between two options of a menu that opens. */
  stagger: 50,
} as const;

interface Palette {
  background: string;
  foreground: string;
  card: string;
  muted: string;
  mutedForeground: string;
  border: string;
  destructive: string;
  stage: string;
}

/** The menus of each preset. */
const PALETTES: Record<string, Palette> = {
  "glass-light": {
    background: "#f3f3f8",
    foreground: "#1b1b24",
    card: "#ffffff",
    muted: "#e4e4ee",
    mutedForeground: "#5d5d70",
    border: "#d5d5e2",
    destructive: "#be123c",
    stage: "#0b0b10",
  },
  "noir-suspense": {
    background: "#0c0c0e",
    foreground: "#e7e5e4",
    card: "#17171a",
    muted: "#26262a",
    mutedForeground: "#a3a09c",
    border: "#333338",
    destructive: "#f87171",
    stage: "#000000",
  },
  "paper-novel": {
    background: "#f6efdf",
    foreground: "#2d2721",
    card: "#fdf9ee",
    muted: "#e9dfc9",
    mutedForeground: "#6b5e4e",
    border: "#d8cbb0",
    destructive: "#b91c1c",
    stage: "#1c1712",
  },
  "cyber-neon": {
    background: "#0b0922",
    foreground: "#e0f2fe",
    card: "#161236",
    muted: "#251f50",
    mutedForeground: "#a3b0d6",
    border: "#3a3172",
    destructive: "#fb7185",
    stage: "#04030d",
  },
};

export type Rgba = readonly [red: number, green: number, blue: number, alpha: number];

/** Reads `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()` or `rgba()`. */
export function parseColor(color: string): Rgba | null {
  const hex = /^#([0-9a-f]{3,8})$/i.exec(color.trim())?.[1];
  if (hex !== undefined) {
    const digits = hex.length <= 4 ? [...hex].map((digit) => digit + digit).join("") : hex;
    const part = (at: number) => Number.parseInt(digits.slice(at, at + 2), 16);
    return [part(0), part(2), part(4), digits.length >= 8 ? part(6) / 255 : 1];
  }
  const parts = /^rgba?\(([^)]+)\)$/i.exec(color.trim())?.[1]?.split(/[\s,/]+/).filter(Boolean).map(Number);
  if (parts === undefined || parts.length < 3 || parts.some(Number.isNaN)) return null;
  return [parts[0]!, parts[1]!, parts[2]!, parts[3] ?? 1];
}

/** `color` at a part of its brightness, opaque, as `#rrggbb`. */
export function darken(color: string, amount: number): string {
  const rgba = parseColor(color);
  if (rgba === null) return color;
  return `#${rgba.slice(0, 3).map((part) => Math.round(part * amount).toString(16).padStart(2, "0")).join("")}`;
}

/** `color` with its opacity multiplied by `alpha`, as `#rrggbbaa`. */
export function fade(color: string, alpha: number): string {
  const [red, green, blue, own] = parseColor(color) ?? [128, 128, 128, 1];
  const digits = (value: number) => Math.round(value).toString(16).padStart(2, "0");
  return `#${digits(red)}${digits(green)}${digits(blue)}${digits(own * alpha * 255)}`;
}

function luminance(color: string): number {
  const linear = (value: number) => {
    const part = value / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  };
  const [red, green, blue] = parseColor(color) ?? [128, 128, 128, 1];
  return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue);
}

/** How well two opaque colors tell apart, from 1 to 21 (WCAG). */
export function contrast(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (light + 0.05) / (dark + 0.05);
}

/** How strong the edge of the dialogue is, in the color of its words. */
const BORDER = 0.16;

const LIGHT_TEXT = "#ffffff";
const DARK_TEXT = "#14141b";

/** The text color that reads best on `color`. */
export function textOn(color: string): string {
  return contrast(color, LIGHT_TEXT) >= contrast(color, DARK_TEXT) ? LIGHT_TEXT : DARK_TEXT;
}

/** What lies between two colors, `amount` of the way from `a` to `b`, opaque, as `#rrggbb`. */
function between(a: string, b: string, amount: number): string {
  const [from, to] = [parseColor(a) ?? [128, 128, 128], parseColor(b) ?? [128, 128, 128]];
  const digits = (at: 0 | 1 | 2) => Math.round(from[at] + (to[at] - from[at]) * amount).toString(16).padStart(2, "0");
  return `#${digits(0)}${digits(1)}${digits(2)}`;
}

/** The first of `colors` that can be read on `ground`, or black or white. */
const readable = (ground: string, ...colors: (string | undefined)[]) =>
  colors.find((color) => color !== undefined && contrast(ground, color) >= 4.5) ?? textOn(ground);

/** The menus of a theme. What it does not give follows from the ground it gives, or else from its preset. */
function paletteOf(theme: ThemeInfo): Palette {
  const preset = PALETTES[theme.preset] ?? PALETTES["glass-light"]!;
  const { menu } = theme;
  const background = menu.background ?? preset.background;
  const foreground = menu.foreground ?? readable(background, preset.foreground);
  const made: Palette =
    menu.background === undefined && menu.foreground === undefined
      ? preset
      : {
          background,
          foreground,
          // A light ground carries lighter cards, a dark one too: away from dark words, or a little towards light ones.
          card: textOn(background) === DARK_TEXT ? between(background, LIGHT_TEXT, 0.5) : between(background, LIGHT_TEXT, 0.06),
          muted: between(background, foreground, 0.12),
          mutedForeground: readable(background, between(foreground, background, 0.3), foreground),
          border: between(background, foreground, 0.2),
          destructive: readable(background, preset.destructive, "#be123c", "#fb7185"),
          stage: preset.stage,
        };
  return {
    ...made,
    card: menu.card ?? made.card,
    muted: menu.muted ?? made.muted,
    mutedForeground: menu.muted_foreground ?? made.mutedForeground,
    border: menu.border ?? made.border,
  };
}

/** Whether a theme has its words without a box: that is clear, and they have an edge of their own. */
export function unboxed(theme: ThemeInfo): boolean {
  const edged = theme.outline !== null || theme.shadow !== null || theme.glow !== null;
  return edged && theme.boxes.dialogue === undefined && (parseColor(theme.dialogue_bg)?.[3] ?? 1) < 0.1;
}

/** How solid the ground is that options and quick actions have where the words have none. */
const GROUND = 0.78;

/** What the dialogue lies on, as solid as the player wants it, from 0 to 1. At 0 only the words are left. */
export function surfaceOf(theme: ThemeInfo, opacity: number) {
  const blur = theme.backdrop_blur_px * opacity;
  const none = unboxed(theme);
  return {
    class: opacity > 0.5 && !none ? "shadow-lg" : "",
    style: {
      backgroundColor: opacity === 1 ? theme.dialogue_bg : fade(theme.dialogue_bg, opacity),
      borderColor: fade(theme.dialogue_text, none ? 0 : BORDER * opacity),
      backdropFilter: blur > 0 ? `blur(${blur}px)` : "none",
    },
  };
}

/** What a bubble and the messages of a phone keep of their ground, however clear the player wants the box. */
const LEAST_GROUND = 0.75;

/** What lies under words that are nothing without it: a bubble, or a phone. */
export function groundOf(theme: ThemeInfo, opacity: number): { backgroundColor: string; borderColor: string; backdropFilter: string } {
  if (!unboxed(theme)) return surfaceOf(theme, Math.max(LEAST_GROUND, opacity)).style;
  return { backgroundColor: fade(textOn(theme.dialogue_text), GROUND), borderColor: fade(theme.dialogue_text, BORDER), backdropFilter: "none" };
}

/** The app theme of a game. It follows the game's fonts as they are read. */
export function gameTheme(theme: ThemeInfo): Theme {
  const palette = paletteOf(theme);
  const colors = {
    background: palette.background,
    foreground: palette.foreground,
    card: palette.card,
    "card-foreground": readable(palette.card, palette.foreground),
    muted: palette.muted,
    "muted-foreground": palette.mutedForeground,
    border: palette.border,
    ring: theme.accent,
    primary: theme.accent,
    "primary-foreground": textOn(theme.accent),
    destructive: palette.destructive,
    dialogue: theme.dialogue_bg,
    "dialogue-foreground": theme.dialogue_text,
    "dialogue-muted": fade(theme.dialogue_text, 0.65),
    "dialogue-border": fade(theme.dialogue_text, BORDER),
    "dialogue-read": theme.read_text ?? theme.dialogue_text,
    "dialogue-ground": unboxed(theme) ? fade(textOn(theme.dialogue_text), GROUND) : theme.dialogue_bg,
    choice: theme.choice_bg ?? (unboxed(theme) ? fade(textOn(theme.choice_text ?? theme.dialogue_text), GROUND) : theme.dialogue_bg),
    "choice-foreground": theme.choice_text ?? theme.dialogue_text,
    nameplate: theme.nameplate_bg,
    "nameplate-foreground": textOn(theme.nameplate_bg),
    stage: palette.stage,
    "stage-foreground": "#f5f5f7",
    "title-foreground": theme.title_text ?? "#f5f5f7",
    scrim: fade(palette.stage, 0.6),
  };
  return {
    cssVars: {
      theme: {
        "font-sans": familyOf(theme.font_family),
        radius: `${theme.radius_px}px`,
        "radius-lg": `${Math.min(theme.radius_px * 1.5, 28)}px`,
      },
      light: colors,
      dark: colors,
    },
  };
}
