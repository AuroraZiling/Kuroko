// Studio's own tokens with those of the open game among them. DESIGN.md says
// what each is for.

import { setTheme } from "nsh";
import { gameTheme, type ThemeInfo } from "kuroko-player-ui";

import own from "../theme.json";

/** What the player's story parts are drawn with; the rest of a game's theme is for its menus. */
const STORY = [
  "primary",
  "primary-foreground",
  "dialogue",
  "dialogue-foreground",
  "dialogue-muted",
  "dialogue-border",
  "dialogue-read",
  "dialogue-ground",
  "choice",
  "choice-foreground",
  "nameplate",
  "nameplate-foreground",
  "stage",
  "stage-foreground",
  "title-foreground",
  "scrim",
] as const;

type Vars = Record<string, string>;

/**
 * Shows the game's colors and corners on the stage, and Studio's everywhere else. While the whole game is played it
 * looks as it does on its own, its menus too: what Studio shows then keeps to the tokens a game has not.
 */
export function wear(look: ThemeInfo, playing = false): void {
  const { theme, light } = gameTheme(look).cssVars as { theme: Vars; light: Vars };
  const story = playing ? light : Object.fromEntries(STORY.map((name) => [name, light[name]!]));
  setTheme({
    cssVars: {
      theme: {
        ...own.cssVars.theme,
        radius: theme.radius!,
        "radius-lg": theme["radius-lg"]!,
        ...(playing ? { "font-sans": theme["font-sans"]! } : {}),
      },
      light: { ...own.cssVars.light, ...story },
      dark: { ...own.cssVars.dark, ...story },
    },
  });
}

/** The class of a game's font, for what shows its text: Studio's own keeps the system's. */
export function storyFont(look: ThemeInfo): string {
  const family = (gameTheme(look).cssVars as { theme: Vars }).theme["font-sans"]!;
  return `font-[family-name:${family.replaceAll(/,\s+/g, ",").replaceAll(" ", "_")}]`;
}
