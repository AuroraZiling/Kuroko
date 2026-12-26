// The colors a game has, and whether its words can be read on them.

import { contrast, parseColor, type Rgba } from "kuroko-player-ui";

import type { Snapshot } from "../native/types";
import type { Swatch } from "../ui";
import { t } from "../words";

/** The colors of the cast and of the theme, each once. */
export function colorsOf({ characters, look }: Snapshot): Swatch[] {
  const all = [
    ...characters.map(({ name, theme_color }) => ({ name, color: theme_color })),
    { name: t("Accent"), color: look.accent },
    { name: t("Nameplate"), color: look.nameplate_bg },
    { name: t("Dialogue text"), color: look.dialogue_text },
  ];
  const known = new Set<string>();
  return all.filter(({ color }) => {
    const same = color.toLowerCase();
    return !known.has(same) && known.add(same);
  });
}

/** What WCAG asks of text of this size. */
const READABLE = 4.5;

/** `color` before something that is wholly dark or bright: `0` or `255`. */
const before = ([red, green, blue, alpha]: Rgba, behind: number) =>
  `rgb(${[red, green, blue].map((part) => Math.round(part * alpha + behind * (1 - alpha))).join(", ")})`;

/** The pictures that `text` cannot be read on in a `box` which lets some of them through. */
export function hardToRead(text: string, box: string): "bright" | "dark" | "any" | null {
  const color = parseColor(box);
  if (color === null) return null;
  const hard = (behind: number) => contrast(text, before(color, behind)) < READABLE;
  const [dark, bright] = [hard(0), hard(255)];
  return dark && bright ? "any" : dark ? "dark" : bright ? "bright" : null;
}

/** Colors for characters who have none of their own yet, apart from one another on a dark stage. */
const FRESH = ["#f472b6", "#60a5fa", "#fbbf24", "#34d399", "#c084fc", "#fb7185", "#22d3ee", "#a3e635"];

/** The color of somebody new, where there are so many already. */
export const freshColor = (others: number): string => FRESH[others % FRESH.length]!;
