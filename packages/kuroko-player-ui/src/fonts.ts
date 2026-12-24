// The fonts a game brings. A theme names the file, text names the family in
// it, and the family is known once the file was read.

import { signal, untracked } from "nsh";

import type { Player } from "./player";

/** The family in each font file that was read. */
const families = signal<Readonly<Record<string, string>>>({});

const BUILT_IN: Record<string, string> = {
  sans: "sans-serif",
  serif: "Georgia, 'Songti SC', 'Noto Serif CJK SC', 'Yu Mincho', serif",
  mono: "ui-monospace, monospace",
};

/** What `fontFamily` takes for a font of `theme.json`: a file that was not read yet is the system's sans serif. */
export function familyOf(name: string): string {
  const known = BUILT_IN[name];
  if (known !== undefined) return known;
  if (!/\.(ttf|otf|woff2?)$/.test(name)) return name;
  const family = families()[name];
  return family === undefined ? BUILT_IN["sans"]! : `'${family}', sans-serif`;
}

/** What a player calls a font: its family, or its file until that was read. */
export function fontName(name: string): string {
  return families()[name] ?? name.replace(/^.*\//, "").replace(/\.\w+$/, "");
}

/** The font of the game's title and of what heads a page. */
export const headingFont = (player: Player) => familyOf(player.game().theme.title_font_family);

/** Has `register` read the font files. One that is no font leaves its text to the system's. */
export async function loadFonts(files: readonly string[], register: (file: string) => Promise<string>): Promise<void> {
  const read = async (file: string) => {
    try {
      const family = await register(file);
      if (untracked(families)[file] !== family) families.update((known) => ({ ...known, [file]: family }));
    } catch (error) {
      console.error(`the font ${file} was not read:`, error);
    }
  };
  await Promise.all(files.map(read));
}
