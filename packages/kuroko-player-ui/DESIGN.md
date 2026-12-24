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
| `choice`, `choice-foreground` | The options of a menu in the story; as the dialogue's, until the theme has `choice_bg` or `choice_text` |
| `dialogue-ground` | Behind the HUD, the clock of a choice, and the quick actions and marks of words without a box; as `dialogue`, unless that is clear and the words have an edge |
| `nameplate`, `nameplate-foreground` | The speaker's name, where the character has no color |
| `stage` | Behind the stage |
| `title-foreground` | The game's name on the title screen |
| `scrim` | Under dialogs and custom screens |
| `radius`, `radius-lg` | Controls and boxes; large surfaces |

## Controls (`src/ui`)

Screens are composed from these only: `Button` (`primary`, `secondary`, `ghost`, `danger`; `sm`, `md`, `lg`),
`IconButton` (`ghost`, `danger`, `stage` for one over a picture), `Slider`, `Switch`, `Choice` (one of a few, as chips under a label), `Tabs`, `Field` (a line to write in), `KeyField` (a key to press), `ButtonField` (the same for a controller), `Page` (a full-window
menu), `Confirm` (may ask for a line of text too), `Toaster`, `Icon`, `Glyph` (the sign of a controller's button), `Hints`.
Each control calls `useControl`: that is how it makes its sound, is reached by a controller, and is read aloud. What lies
over the rest stands in a `Layer`, so that a controller stays in it. Icons are one family, drawn on 24 points with a stroke of 2 and round ends.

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

The graphics card draws the stage (`crates/kuroko-stage-gpu`); in a browser without WebGPU, and until it has started,
views draw the same picture. The two look alike in everything. A video lies under the card's picture, which is clear
where the video shows.

| Change | Motion | Reduced |
|---|---|---|
| Background or CG changes | The script's transition, or the game's own | Cross-fade |
| Character enters, leaves | The script's animation: fade, slide 160 points, or pop from 0.92 | Fade |
| Character moves without a cue (formation) | Glides, 400 ms, ease-in-out | Jumps |
| Expression, outfit or pose changes | The new picture fades in over the old, 160 ms | Same |
| Prop comes, moves, leaves | As characters do, by the script's animation; nobody's turn to speak dims it | Fade, jumps |
| Speaker changes | Others dim, speaker grows by 1.02, 180 ms | Same, no growth |
| Camera | Zoom and pan together, the script's duration | Jumps |
| Something is turned, colored, half clear | Glides there with the move it is part of | Jumps; color and opacity still glide |
| A movement plays once | Its keys, over where they stand; it ends in the stage the script has | At its end at once |
| A movement repeats | Around and around; stopped, it comes to rest in 400 ms. Still while a menu is open | At rest |
| Somebody speaks | The mouth follows the voice, twenty times a second, or moves while the line is written | Shut |
| Somebody blinks | Once in four seconds at no regular time, now and then twice | Eyes open |
| Pictures with frames | One after the other, at their rate | The first, or the last of `once` |
| Shake | Decays over its duration | None |
| Flash | White, falling off | Dimmed to a third |
| An effect of the game's own | Its strength rises and falls over the script's duration | The same, and its time stands still |
| Weather, glitch | Continuous while they last, still while a menu is open | Still |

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

### Bubbles

| Change | Motion | Reduced |
|---|---|---|
| Bubble appears | Grows from its tail, 0.94 to 1, `settle` | Fade |
| Who speaks changes | The old one is gone, the new one appears at the new speaker | Fade |
| The speaker walks, the camera moves | The bubble goes with them, in the same time and with the same easing | Jumps |
| Text | Revealed in place: the bubble has its whole size from the start | Same |
| Options | As in every menu, at the foot of the stage | Fade together |

### Messages

| Change | Motion | Reduced |
|---|---|---|
| The phone appears, disappears | Fades, `base` | Same |
| A message comes | Whole, never letter by letter: it rises 10 points and fades in, `base` | Fade |
| Older messages | Move up by the height of the new one, at once: they are not what is read | Same |
| The last message waits | The mark under it breathes | Still |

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
| A controller comes to a control | The ring is there at once: it follows a hand | Same |
| A controller is taken up, put down | Its signs take the place of icons at once; the row at the foot of the menu fades, `base` | Same |
| Dialog opens, also the card of a glossary's entry | Fades and grows from 0.96, `settle` | Fade |
| Next, last entry on the card | At once: entries are compared | Same |

### Story map

| Change | Motion | Reduced |
|---|---|---|
| Page opens on the map | It stands where the story is, or shows all of it if that can be read | Same |
| Board dragged, wheel turned, pinched | Follows the pointer; a wheel with steps glides, 120 ms, ease-out | Follows; steps jump |
| Zoom buttons, whole story | Around the middle, 120 and 180 ms, ease-out | Jumps |
| Focus moves to a card out of view | The board moves just so far, 180 ms, ease-out | Jumps |
| Card hovered, focused, pressed | Accent edge, ring, 0.97, `fast`; its ways get the accent at once | Same, no scale |
| Map and list change places | Cross-fade, `fast` | Same |
| A part is chosen | The question of a loaded save, then the story is there at once | Same |

### Replays

| Change | Motion | Reduced |
|---|---|---|
| Row hovered, focused, pressed | Accent edge, ring, 0.97, `fast` | Same, no scale |
| Replay starts | The menu goes as for a loaded save; the scene plays from its first staging | Same |
| Replay ends, by itself or by the player | The story, or the title, is there at once; the gallery opens over it | Same |

## Bubbles and messages

- **A bubble belongs to a mouth.** Its tail points to `bubble_anchor` of the speaker, wherever they walk and wherever the
  camera looks. It stands at the side with more room, clear of the other faces, and never leaves the window. With no room at
  either side it goes under the face.
- **What nobody on the stage says stands at the foot,** in the middle, without a tail: narration, thoughts, a voice from
  the next room. Somebody with a face keeps it there.
- **Bubbles are narrow.** 440 points at most, so that a line is two or three rows. The checks say when one is too long.
- **Bubbles and messages always have a ground.** The player's setting for the box makes it lighter, never lighter than
  three quarters: words over a picture without one could not be read.
- **A phone looks like a phone.** Whose phone it is writes at the right, in the accent; everybody else at the left with
  the first letter of their name; a date or a remark stands in the middle. The options are the answers one could send.
- **Neither has a bar of its own.** The quick actions stand at the foot of the stage, on their own ground.

## Story map

A game that has one (`flowchart`) shows it as a page of the menu: a card for each part, from the left to the right, and
the ways between them. A way that comes back, as after a call, is dashed. A part not read yet is an empty card with a
lock, or is not there at all, as the game wants it; what is told of the rest is only how much of it there is. Beside the
map there is the same as a list, in the order the story goes, for whoever does not see a picture or has a small screen:
it is what opens on a phone. The arrow keys go from card to card, and one Tab leaves the board.

Choosing a part goes back to the last visit there, as if a save made then was loaded, and asks as a save does. A part
read before the game kept the way back says so when it is pressed.

## Replays

A scene the gallery lists opens once it was read to its end. While it is read again the story waits: there is no
saving, loading or map, the quick actions have an end button in their place, and so has the menu. Nothing in it is kept,
but the settings are the player's own there too.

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

A game may bring the words for a language that has no file here, or say one of them in its own way: `menu` in its
`locales/<language>.json`. A word nobody has is English.

A German or a Russian label can be twice as long. The quick bar measures its words and shows icons alone where they do
not fit; everything else wraps, or has room.

In Arabic, Hebrew, Persian and Urdu the menus are laid out from the right: use `start` and `end`, never `left` and
`right`, and turn an icon that points along the way of reading. The stage and the story map do not turn: what the writer
put at the left stays there. In a line each word is ordered by itself, so a number or a foreign name keeps its own
direction. In a script whose letters join, a line appears a word at a time, and `{shake}` and `{wave}` move whole words.

A game in one language shows no language setting. The second language is never a substitute for the first: it has its own
accessible text, and a screen reader hears the line before it.

## Reading aloud

For who does not see the screen well and has no screen reader, a voice of the device reads what is there (`src/voicing`).
It is off until the player turns it on, with V from the first screen on, and says nothing while a screen reader runs:
that reads the same already. What is new cuts what is being said. The name of who speaks is read when it is somebody
else than before; a line with a recorded voice is not read. What a player comes to says its name, its value and its hint,
and its value alone as that changes. D describes the picture with the words the scripts have for it. In auto mode the
story waits for the voice, and so does the clock on a choice.

A control's `label`, `state` and `hint` are what is read. What is only drawn has to be said another way.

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
F9 do so quickly, B opens the backlog, C the settings. V reads aloud or stops doing so, everywhere, and D describes the
picture. In a game with a glossary, G explains the words of the line: on
Windows, Linux and macOS a word inside a text is no stop of Tab, so the key and the quick action are the way there. The player can change each of these in the settings; only what
they changed is kept. Two actions on one key are pointed out, and the one they changed runs.

What always works cannot be changed, so that nobody locks themselves out: Enter advances, Escape opens the menu and
closes what is on top, 1 to 9 and the arrows choose, Ctrl held skips, the wheel goes back, a right-click hides the
interface. Every control is also a stop of Tab. The story's keys are bound only while the story has the window; during a
custom screen only Escape and the quick keys stay, as the letters may be typed into it.

## Controller

`src/pad/buttons.ts` is the table of the buttons. The directions, or the left stick, go to the nearest control that way;
left and right change a slider. One button chooses and reads on, the one beside it goes back: out of a page, away from a
control, back a line. The menu button opens and closes the menu, and the shoulders turn its pages. These stay as they
are; the other buttons do what the keys do, and the settings change them once a controller was used. On a controller of
Nintendo's, A at the right chooses, as its players expect.

The keyboard's ring shows only for the keyboard, so a control a controller is at has the same ring from `useControl`.
While a controller is used, the quick actions show the signs of its buttons and the menu has a row of them at its foot,
with the letters or the shapes that are on it. A key, or the mouse moving, ends that at once.

What a game shows of its own is within reach only if it says so (`reach`).

## On the web and by touch

On the web the browser has the full-screen switch and the size of the window, so the settings show neither.

By touch: a tap advances, a swipe to the right goes back, a swipe up opens the backlog, a long press hides the
interface.
