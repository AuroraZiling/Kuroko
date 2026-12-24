# The player's design

Kuroko are the stagehands in black: on stage all evening, never looked at. The player's interface does the same. The
picture and the words are the show; everything else keeps still, stays at the edges, and answers at once when touched.

## Principles

- **The story has the screen.** One surface at a time: the dialogue, or a menu over it, never both.
- **A game looks like itself.** Every color, radius and font comes from the game's `theme.json`, through the tokens
  below. No component names a color. Characters' colors and `{color}` are the writer's data.
- **Nothing moves the words.** A line is laid out once, whole; revealing it changes visibility only.
- **A game may bring a part of its own** (`ui/*.tsx`): the title, the dialogue, the choices, the menu, the HUD. It gets
  what the built-in part shows and calls what that calls, no more. One that fails gives way to the built-in one.
- **Every state is the VM's.** The interface shows steps and sends commands. It decides nothing about the story.
- **Missing art is a storyboard.** A placeholder says what belongs there, in the character's color, and looks meant.

## Scale

The stage is 1920 × 1080 logical points, scaled to the window. The interface is laid out for 1280 × 720 and scaled with
the stage, never below 0.62, so that dialogue stays above 13 points on a phone. On a tall window the interface takes the
whole window and the stage sits in its middle. Design in interface points: a 44-point target is `h-11`.

| Step | Points | Use |
|---|---|---|
| `text-xs` | 12 | Slot numbers, dates, hints |
| `text-sm` | 14 | Quick actions, secondary text |
| `text-base` | 16 | Controls, lists |
| `text-xl` | 20 | Titles of menus, the nameplate |
| dialogue | `typography.dialogue_font_size` | Dialogue, choices |
| second language | 0.72 of the text above it, never below 14 | Under a line, an option, a line of the backlog |
| `text-6xl` | 60 | The game's title |

Spacing follows Tailwind's scale; menus use 48 at the sides, 24 between sections and 12 between items.

## Tokens

`src/theme.ts` turns the resolved `theme.json` into these. The menus' palette belongs to the preset until the writer sets
a color of it: from a background of their own the other colors follow. The game's title and the headings are in
`title_font_family`, everything else in `font_family`; the files of both are read before the first screen.

The dialogue box, the nameplate and the choices can be pictures (`boxes`). They are drawn in nine parts, so that the
corners keep their shape, and take the place of color, corner, blur and shadow. The box stands at the bottom, in the
middle or at the top of the stage; the HUD and the choices make room for it.

| Token | Role |
|---|---|
| `background`, `foreground` | Menus |
| `card`, `card-foreground` | Slots, rows, dialogs |
| `muted`, `muted-foreground` | Tracks, secondary text |
| `border`, `ring` | Hairlines, keyboard focus |
| `primary`, `primary-foreground` | The accent: main action, value, selection |
| `destructive` | Deleting a save |
| `dialogue`, `dialogue-foreground`, `dialogue-muted` | The dialogue box, choices, the HUD |
| `dialogue-read` | Lines read before and options chosen before; as the text, until the theme has `read_text` |
| `dialogue-ground` | Behind choices, the HUD, and the quick actions and marks of words without a box; as `dialogue`, unless that is clear and the words have an edge |
| `nameplate`, `nameplate-foreground` | The speaker's name, where the character has no color |
| `stage` | Behind the stage |
| `scrim` | Under dialogs and custom screens |
| `radius`, `radius-lg` | Controls and boxes; large surfaces |

## Controls (`src/ui`)

Screens are composed from these only: `Button` (`primary`, `secondary`, `ghost`, `danger`; `sm`, `md`, `lg`),
`IconButton` (`ghost`, `danger`, `stage` for one over a picture), `Slider`, `Switch`, `Choice` (one of a few, as chips under a label), `Tabs`, `Field` (a line to write in), `KeyField` (a key to press), `Page` (a full-window
menu), `Confirm` (may ask for a line of text too), `Toaster`, `Icon`. Icons are one family, drawn on 24 points with a stroke of 2 and round ends.

Hover washes the surface, pressing scales it (0.97, small controls 0.94), the keyboard's focus shows a ring of 2 points
in `ring`. Targets are at least 44 points high, the quick actions through their hit area.

## Motion

| Token | Value | Use |
|---|---|---|
| `fast` | 120 ms, ease-out | Press, hover |
| `base` | 200 ms, ease-out | Selections, small surfaces |
| `slow` | 320 ms, ease-in-out | Pages, the interface hiding |
| `settle` | spring 320 / 30 | Choices, dialogs |

The staging's own durations are the script's. "Reduced" is what a player who asked for less motion sees.

## Words

A player sets the size of the words (0.75 to 2 times the theme's), their font, if the theme offers others, and how much
of the picture the box lets through. The size and the font are for what is told: dialogue, choices, the second language
and the backlog. The interface keeps its own.

The box grows with its words up to most of the stage, or not quite half of it beside a menu. Beyond that the line moves
up in it by whole rows as it is written, and what shows at once is turned by the screenful, with a mark at the foot
while there is more. A row is never cut through. Options that do not fit scroll.

A theme can give the words a `shadow`, a `glow` and an `outline`, for a game without a box. The outline is the same
words four times behind the line, each with a sharp shadow of itself on the other side: eight directions, measured once
and never laid out again. It is for the dialogue only, and grows with the text. A box that is clear has no edge and no
shadow either. Where the player lets less than half of the box stay, words with no edge of their own get an outline.

The writer can make words bold, slanted, or put them in a font the theme names under `typography.fonts`. A player who
chose a reading font sees that one instead: they chose it to be able to read.

A word with an entry in the glossary has a dotted line under it, in its own color, for as long as the entry is written.
It is part of the text, not a control on it: it breaks and wraps with its line. A press on one that is still hidden goes
on, as a press beside it does.

What was read before says so in color, and only where the theme has `read_text`. For an option chosen before, a screen
reader says it in words.

### Faces

A character with a `face` shows it at the side of the box that `dialogue.face` names, resting on the row of the quick
actions, and the nameplate and the words move beside it. It may stand higher than the box. The words keep their place
while one speaker follows the other, as long as both have a face. A full-screen page of text has none.

### Stage

The graphics card draws the stage (`crates/kuroko-stage-gpu`); on the web, and until it has started, views draw the same
picture. The two look alike in everything but the two rows that say so.

| Change | Motion | Reduced |
|---|---|---|
| Background or CG changes | The script's transition; views have a dissolve for a `rule` | Cross-fade |
| Character enters, leaves | The script's animation: fade, slide 160 points, or pop from 0.92 | Fade |
| Character moves without a cue (formation) | Glides, 400 ms, ease-in-out | Jumps |
| Expression, outfit or pose changes | The new picture fades in over the old, 160 ms | Same |
| Prop comes, moves, leaves | As characters do, by the script's animation; nobody's turn to speak dims it | Fade, jumps |
| Speaker changes | Others dim, speaker grows by 1.02, 180 ms | Same, no growth |
| Camera | Zoom and pan together, the script's duration | Jumps |
| Shake | Decays over its duration | None |
| Flash | White, falling off | Dimmed to a third |
| An effect of the game's own | Its strength rises and falls over the script's duration | The same, and its time stands still |
| Rain, snow, petals, dust, glitch | Continuous while they last, still while a menu is open; from views, weather is flat and simpler | Still |

### Dialogue

| Change | Motion | Reduced |
|---|---|---|
| Box appears, disappears | Rises 12 points and fades, `base` | Fade |
| Text | Revealed at the player's speed, in place | Same |
| Face changes with its expression | None: it changes with the words | |
| `{shake}`, `{wave}` | Letters move in their own boxes | Still |
| Second language | Whole from the start, under the line, and quieter: nobody waits for it | Same |
| Language changed | The line stands there whole in the new one; it is not written again | Same |
| Line finished | The mark at the end breathes, 2 points | Still |
| Speaker's name changes | None: it belongs to the line | |
| A line too long for its box | Moves up by whole rows, `base`, ease-out | Jumps |
| Last choice, next choice | The picture and the words are there at once | Same |
| Auto and skip | The button fills with the accent, `fast` | Same |
| Interface hidden | Fades, `slow` | Same |

### Choices, calls, HUD

The HUD stands in its corner of the stage; in a bottom corner it stands above the dialogue box, however tall that is.

| Change | Motion | Reduced |
|---|---|---|
| Menu opens | Options rise 16 points, 50 ms apart, `settle` | Fade together |
| Option hovered, focused | Wash, accent edge, `fast` | Same |
| Option chosen | It stays while the others fade, `base` | Same |
| Time to choose runs out | The bar gets shorter ten times a second, no easing; the seconds count beside it | The same: it is a value, not an ornament |
| Time is over | The option that is taken shows as chosen, `base`, then the story goes on | Same |
| Custom screen opens | Scrim fades, content rises, `base` | Fade |
| HUD value changes | None: it is read, not watched | |
| Ending | Its title fades in over the last picture, 900 ms, and stays 1.5 s before a press leaves it | Same |

### Menus

| Change | Motion | Reduced |
|---|---|---|
| Title appears | Title, then the menu, 60 ms apart, `slow` | Fade |
| Page opens, closes | Fades; opening, it grows from 0.985, `settle` | Fade |
| Tab, page of slots changes | The mark slides, `base`; the content cross-fades, `fast` | Fade |
| Save written | The slot's picture fades in, `slow`; a toast comes down from the top, 200 ms | Fade |
| Save locked, unlocked; key changed | The icon, the key: at once | Same |
| Picture opens, closes | Fades, `fast`. The next one is there at once: variants of a picture are compared | Same |
| Piece of music starts, ends | Its row has the accent's edge and a pause icon, `fast`. The music itself fades | Same |
| Sample of the settings | Follows the slider, no easing | Same |
| Slider dragged | Follows the pointer, no easing | Same |
| Switch | Thumb slides, `base` | Jumps |
| Choice | The chip fills with the accent, `fast` | Same |
| Dialog opens, also the card of a glossary's entry | Fades and grows from 0.96, `settle` | Fade |
| Next, last entry on the card | At once: entries are compared | Same |

## Glossary

A press on a word opens a card over the story, which waits, with its clock if it has one. The card steps through the
words of the line, and a word in an entry leads on to that entry and back again. The menu has a page with every entry
the player met, in the order of their titles, and how many there are. A game without a glossary shows nothing of it.

## A clock on a choice

The bar stands above the options, in their own colors and as wide as they are. The time stands still while anything is
over the story: a menu, a question, a card, the hidden interface, another window. The settings give twice or four times
the time, or no limit; they show this only in a game that has such a choice. Skipping stops at it as at any other.

## Languages

The interface speaks the language the story is told in, not the device's: a page of Japanese under English buttons looks
unfinished. Its words are in `locales/`, one file a language, English where there is none. Read them with `t` inside the
JSX, so that they follow a change; a constant holds a key, never a word. Labels are as short as in English, since a
German or a Japanese one has to fit the same quick bar.

A game in one language shows no language setting. The second language is never a substitute for the first: it has its own
accessible text, and a screen reader hears the line before it.

## Sound

The interface is silent, unless the theme has `sounds`: for coming to a control, pressing one, and the menu or a question
opening and closing. Of what happens at one moment one sound is heard, and coming to a control makes none just after
another, since the focus moves by itself then. They have a volume of their own and never lower the music. A press on the
stage has no sound: reading on is not using the interface.

The gallery's music room plays on the music's bus. Closing the gallery, or going on with the story, gives back what
belongs there. While a piece plays, the system's own media controls show it.

## Storyboards

A background without a picture says what it is in the top left corner, where characters rarely stand. A character
without one is a figure in shades of their color, opaque, with name, expression and stage direction. Each gradient has a
solid color under it: while a screen effect is on, the web draws the stage without gradients.

## Keyboard

`src/keys.ts` is the table of what the keys do: Space advances, Page Up goes back a line, Shift with Page Up and Page
Down goes to the last and the next choice, F skips, A toggles auto, H hides the interface, S and L save and load, F5 and
F9 do so quickly, B opens the backlog, C the settings. In a game with a glossary, G explains the words of the line: on
Windows, Linux and macOS a word inside a text is no stop of Tab, so the key and the quick action are the way there. The player can change each of these in the settings; only what
they changed is kept. Two actions on one key are pointed out, and the one they changed runs.

What always works cannot be changed, so that nobody locks themselves out: Enter advances, Escape opens the menu and
closes what is on top, 1 to 9 and the arrows choose, Ctrl held skips, the wheel goes back, a right-click hides the
interface. Every control is also a stop of Tab. The story's keys are bound only while the story has the window; during a
custom screen only Escape and the quick keys stay, as the letters may be typed into it.

On the web the browser has the full-screen switch and the size of the window, so the settings show neither.

By touch: a tap advances, a swipe to the right goes back, a swipe up opens the backlog, a long press hides the
interface.
