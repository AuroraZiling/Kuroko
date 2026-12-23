# The Studio's design

Kuroko are the stagehands in black: they move the scenery while the audience looks at the play. The Studio is their
side of the stage. The script and the picture are what a writer looks at; everything else is quiet, near, and gone when
it is not needed.

## Principles

- **The files are the truth.** Every panel shows what is in the game's folder. Controls save as they are used, text
  saves when it is left, and nothing the Studio keeps for itself is needed to open a game elsewhere.
- **The caret is the playhead.** Where the caret is, the stage is. There is no separate timeline to keep in step.
- **One script, two ways to write it.** What the visual editor cannot say it shows as it is written. Neither way
  rewrites what the writer did not touch.
- **Say what is missing where it is missing.** A picture that is not there yet is a dashed frame with its description,
  and a file to drop on it. Nothing stops for it.
- **The game's look stays on the stage.** Only the stage, the dialogue box and the presets show the game's colors. The
  rest is the Studio's own, so that no theme makes the tool hard to read.

## Layout

A bar of 40 points holds the game's menu, the four workspaces, the search and the play button. Below it each workspace
is a set of docks the writer arranges; their arrangement is kept per workspace. The window is 1480 × 920 at first and
not smaller than 1024 × 640.

| Workspace | Left | Middle | Right | Bottom |
|---|---|---|---|---|
| Bible and cast | Cast, lorebook | A card or page, variables | | |
| Storyboard | | The parts of the story and the ways between them | | |
| Stage and script | Scenes, assets | The script | Stage, details | Problems, unresolved assets (closed) |
| Theme and export | Theme, values on screen | Preview | Export | |

## Playing

Play is at once: the game opens in Studio's window, over the workspaces, which wait as they were left. A bar of the same
40 points stays, with the way back at its left. Under it everything is the game's: its theme, its font, its menus, its
keys. It takes in every edit while it is played, and when it is left the caret is at the line the story was at. Its saves
and settings are kept with Studio's own, apart from those of the exported game.

What a game's own TSX does is stood in for there. That runs only in a window of its own, a program that Studio packages
first and that cannot take Studio down with it. The game is played in one place at a time.

## The storyboard

A card is a part of the story (a label), 216 × 60. Its first line has its title and how many lines are in it, its second
what is odd about it, else its ending, else its scene. A line is every way from one card to another, and the words on it
are what the reader chooses. Cards stand in columns from the start to the endings; what nothing leads to stands below.

| Sign | Says |
|---|---|
| Play, in the accent | The story starts here |
| Flag, green | An ending |
| Triangle in `warning` | Nothing leads here (then the edge is dashed too), or the story just stops |
| Triangle in `destructive` | It leads to a label that is not there |
| Braces before the words | Only if something is true; a line that needs it always is dashed |

Where cards were put by hand is kept in `.cache/flow-layout.json`. The script knows nothing of it.

## Scale

| Step | Points | Use |
|---|---|---|
| `text-xs` | 12 | Labels, tabs, hints, details |
| `text-sm` | 14 | Controls, rows, forms |
| `text-base` | 16 | The script, pages, titles of dialogs |
| `text-xl` and up | 20 | Titles of scenes and cards |

Controls are 28 (`sm`) or 32 (`md`) points high, rows 28, tabs 32, headings of panels 36. Space is 4, 6, 8, 12, 16, 24.

## Tokens

`theme.json` has them for light and dark. Screens name roles, never colors; the game's own colors (characters, presets,
swatches) are data and come through `style`.

| Token | Role |
|---|---|
| `background` | The bar, tab strips, around the stage |
| `panel` | Panels |
| `card`, `popover`, `field` | Cards, what floats, what is typed in |
| `muted` | Tracks, quiet cards in the script |
| `foreground`, `muted-foreground`, `faint` | Text, its labels, its details |
| `border`, `input` | Hairlines, edges of controls |
| `hover`, `press`, `chosen` | Washes over any surface |
| `accent` | The main action, what is chosen, the caret. Persimmon |
| `success`, `warning`, `destructive` | Done and endings, missing and to look at, broken and taking away |
| `ring` | The keyboard's focus |
| `tip`, `thumb`, `veil` | Tooltips, the handle of sliders and switches, under dialogs |
| `radius-control`, `radius-card`, `radius-popup` | 6, 8 and 10 points |

`src/theme.ts` adds the open game's `primary`, `dialogue*`, `nameplate*`, `stage*`, `scrim`, `radius` and `radius-lg`:
the player's own components on the stage are drawn with those. The Studio's controls do not use them.

A theme is the whole window's, so a game that is played there takes the other tokens it has too, such as `background`,
`card`, `muted-foreground`, `border` and the font. What Studio shows over it, its bar and its notices, keeps to those no
game has: `popover`, `popover-foreground`, `faint`, `accent` and `accent-foreground`.

## Controls (`src/ui`)

Screens are composed from these only: `Button`, `IconButton`, `ButtonFace`, `TextInput`, `NumberInput`, `Slider`,
`Switch`, `Select`, `Suggest` (one of a list, or what is typed), `ColorInput`, `Tabs`, `Menu`, `ContextMenu`, `Popover`,
`Dialog`, `Tooltip`, `Toaster`, and for panels `Heading`, `Section`, `Sheet`, `Field`, `Row`, `Empty`. Each wraps its
counterpart in `nsh/base`. Icons are one family, drawn on 24 points with a stroke of 1.8 and round ends.

An icon alone always has a tooltip, with its keys where it has some. What takes something away is red and last, and the
file's last version stays in `.cache/recovered`.

## Motion

| Token | Value | Use |
|---|---|---|
| fast | 120 ms, ease-out | Hover, press, popups |
| base | 180 ms, ease-out | Switches, notices |

"Reduced" is what a writer who asked for less motion sees. What the pointer drags follows it in the same frame.

| Change | Motion | Reduced |
|---|---|---|
| A control is hovered, pressed | Its wash, fast | Same |
| Menu, select, popover opens | Down 4 points and in, fast; out, it fades | At once |
| Dialog and search open | Fade with their veil | Same |
| Tooltip | Fades, fast, after a rest of the pointer | Same |
| Workspace, editor mode, view changes | The mark slides to the new one | At once |
| Switch turns | Thumb slides, base | At once |
| The storyboard is dragged, a card on it | Follows the pointer, and the lines follow the card | Same |
| The storyboard scrolls, zooms by a notch | Glides there around the pointer, fast; a touchpad moves it directly | At once |
| The storyboard goes to a part, shows everything | Travels there, base | At once |
| Cards find new places | Slide there with their lines, base | At once |
| A card or a line is chosen | Its edge and its lines take the accent, fast | Same |
| Notice comes, goes | Up 12 points and in, base; out, it fades | At once |
| Panels are resized, tabs dragged | Follow the pointer; the place to drop is outlined | Same |
| A block of the script is dragged | A copy of its words at the pointer, a line where it lands | Same |
| Files are dragged over a card | The card takes the accent, fast | Same |
| Somebody is dragged on the stage | They follow the pointer, and hold on to the script's named places | Same |
| The rehearsal moves the caret | The script scrolls to it | Same |
| Exporting | A bar that breathes, and what is being done | A still bar |
| The game opens in Studio, and is left | None: it is there at once | |
| Preparing the game's own window | None: a notice says what is being done | |
| The stage | As the player's DESIGN.md | As there |

## Keyboard

| Keys | Do |
|---|---|
| Ctrl+1 to Ctrl+4 | The workspaces |
| Ctrl+K | Find a line, a label, a character, a page |
| Ctrl+S | Save everything |
| F5, Shift+F5 | Play from the title, from the line at the caret |
| Shift+F5 in the game | Back to Studio. Every other key is the game's |
| `/`, `@`, `{` in the script | Staging and story, a character's line, a tag inside a line |
| Ctrl+Enter in the script | The form of the card or line at the caret |
| Alt+Up, Alt+Down in the script | Move the block |
| Arrows on the storyboard | To the part in that direction; with Alt they move the card |
| Enter on a card or on the words of a line | Opens where it is written |
| Plus, minus, 0 on the storyboard | Nearer, farther, the whole story |
| Space, Page Up on the stage | On, and back |
| Arrows on somebody on the stage | Move them by a hundredth, with Shift by five |

Ctrl is Command on a Mac. Everything is also a stop of Tab, and says its name and state to a screen reader.

## Words

Buttons say what they do ("Export for Web"), and a message says what happened and what is left to do. A notice goes by
itself, unless it offers something or says what still goes on: then it stays until it is answered or no longer true. The
files' own words (`@show`, `label`) are used where the writer will meet them in the source, and plain ones elsewhere.
