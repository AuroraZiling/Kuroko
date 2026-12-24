// How the story's words look: as the theme says, and as the player likes to read them.

import { familyOf } from "../fonts";
import type { Player } from "../player";
import { textOn, unboxed } from "../theme";
import type { TextLook } from "./RichText";

/** The font the player reads in, if it is not the theme's own. */
export function readerFont(player: Player): string | undefined {
  const { readerFont: font } = player;
  return font === null ? undefined : familyOf(font);
}

/** The fonts the game sets some of its words in. A player who chose a font to read in reads all of them in that. */
export function wordFonts(player: Player): Readonly<Record<string, string>> | undefined {
  return player.readerFont === null ? player.game().theme.fonts : undefined;
}

/** What words have that lie on a ground of their own, as those of the options and the menus do. */
export const plainLook = (player: Player): TextLook => ({ font: readerFont(player), fonts: wordFonts(player) });

/** How wide the line around words is that have lost their box. */
const LINE = 1.5;

/** The theme counts on its box, and the player lets most of it go. */
const letGo = (player: Player) => player.preferences().box_opacity < 0.5;

/** The words over the stage, which have a shadow, a glow or an outline of the theme's. */
export function wordsLook(player: Player): TextLook {
  const { shadow, glow, outline, dialogue_font_size, dialogue_text } = player.game().theme;
  const look = { ...plainLook(player), base: dialogue_font_size };
  if (shadow || glow || outline) {
    return { ...look, shadow: shadow ?? (glow ? { x: 0, y: 0, ...glow } : undefined), outline: outline ?? undefined };
  }
  return letGo(player) ? { ...look, outline: { color: textOn(dialogue_text), width: LINE } } : look;
}

/** Whether the words stand on the picture itself: what goes with them needs a ground of its own then. */
export const bare = (player: Player) => unboxed(player.game().theme) || letGo(player);
