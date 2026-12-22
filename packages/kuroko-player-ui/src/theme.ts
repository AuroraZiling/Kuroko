// From a game's `theme.json` to the tokens every class and component uses,
// and the interface's motion. DESIGN.md says what each is for.

import type { Theme } from "nsh";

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

const LIGHT_TEXT = "#ffffff";
const DARK_TEXT = "#14141b";

/** The text color that reads best on `color`. */
export function textOn(color: string): string {
  return contrast(color, LIGHT_TEXT) >= contrast(color, DARK_TEXT) ? LIGHT_TEXT : DARK_TEXT;
}

const FAMILIES: Record<string, string> = {
  sans: "sans-serif",
  serif: "Georgia, 'Songti SC', 'Noto Serif CJK SC', 'Yu Mincho', serif",
  mono: "ui-monospace, monospace",
};

/** The app theme of a game. */
export function gameTheme(theme: ThemeInfo): Theme {
  const palette = PALETTES[theme.preset] ?? PALETTES["glass-light"]!;
  const colors = {
    background: palette.background,
    foreground: palette.foreground,
    card: palette.card,
    "card-foreground": palette.foreground,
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
    "dialogue-border": fade(theme.dialogue_text, 0.16),
    nameplate: theme.nameplate_bg,
    "nameplate-foreground": textOn(theme.nameplate_bg),
    stage: palette.stage,
    "stage-foreground": "#f5f5f7",
    scrim: fade(palette.stage, 0.6),
  };
  return {
    cssVars: {
      theme: {
        "font-sans": FAMILIES[theme.font_family] ?? theme.font_family,
        radius: `${theme.radius_px}px`,
        "radius-lg": `${Math.min(theme.radius_px * 1.5, 28)}px`,
      },
      light: colors,
      dark: colors,
    },
  };
}
