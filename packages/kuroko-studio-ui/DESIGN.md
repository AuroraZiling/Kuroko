# The Studio's design

Kuroko are the stagehands in black: they move the scenery while the audience looks at the play. The Studio is their
side of the stage. The script and the picture are what a writer looks at; everything else is quiet, near, and gone when
it is not needed.

## Principles

- **The files are the truth.** Every panel shows what is in the game's folder. Controls save as they are used, text
  saves when it is left, and nothing the Studio keeps for itself is needed to open a game elsewhere.
- **The caret is the playhead.** Where the caret is, the stage is. There is no timeline of the story to keep in step; the
  only one there is draws a single movement.
- **One script, two ways to write it.** What the visual editor cannot say it shows as it is written. Neither way
  rewrites what the writer did not touch.
- **Say what is missing where it is missing.** A picture that is not there yet is a dashed frame with its description,
  and a file to drop on it. Nothing stops for it.
- **The game's look stays on the stage.** Only the stage, the dialogue box and the presets show the game's colors. The
  rest is the Studio's own, so that no theme makes the tool hard to read.

## Layout

Everything has one place, and stays there. The window is 1480 × 920 at first and not smaller than 1024 × 640.

- **The bar**, 48 points: the game's menu at the left, the four workspaces in the middle, and at the right what can be
  done from anywhere: the search, Share and Play, with the drawer's switch before them while the script is open. It is
  the only way from one part of the game to another.
- **The workspace**, all the rest: panes side by side. The lines between them can be dragged; drawer and stage can be
  hidden. Sizes and what is hidden are kept.
- **The status bar**, 26 points: how many problems there are and how many assets are missing, the line on the stage, and
  whether everything is saved. Each of these is said here and nowhere else.

| Workspace | Beside the page | Page | Stage |
|---|---|---|---|
| Write | The drawer: Outline, Cast or Assets | The script | The rehearsal, and the details below it |
| Story Map | | The map, from edge to edge | |
| Bible | The parts of the game by name, and a list where a part has pages | One character, one note, the pictures, the sounds, the variables, the numbers and texts of the languages | The rehearsal, beside the texts and the voices of a language |
| Look | The controls: theme, title screen, arrangement, HUD, reading again | | What is being set, large |

**The drawer** has what a writer reaches for while writing: the scenes and their labels, the faces of the cast, and
pictures and sounds. **The Bible** is where the same things are made and looked after. It has three groups: the story
(Cast, Notes), the media (Pictures, Sound) and the system (Variables, Languages).

**The stage is never dark** while the game can be read. Before a caret is anywhere it shows the first line of the open scene. Where a line has no
picture behind it, a storyboard says so.

**The details below the stage** are the form of what the caret is on, and then what is on the stage: who speaks, who
stands where with which face, the picture behind them and how it came. That part is there whatever the caret is on.

**What to look at** is a drawer at the foot of the window. It is closed until a count of the status bar is pressed, and
shows what is wrong, or else the assets that are missing. Missing assets are no problem and are not counted as one. A
movement that is being drawn has the same place, and the problems wait behind it.

Without a game there is the start screen: the games of before by their covers, or, the first time, the three ways to one.

## The library

Cast, pictures, sound and variables are what the story is made of, and everything there goes into the script or onto the
stage the same way, from the drawer and from the Bible: it is dragged there, or pressed, which puts it in at the line on
the stage. A page of the Bible steps aside for the script while something is dragged out of it.

- **An item looks like what it is.** A picture is its picture, somebody is their face, a sound has its length and can be
  listened to on its own. What is still to be made is a dashed frame with its description, and takes its file.
- **The place says what will happen**, before anything is let go: a bar between two things, a frame around what will
  change, and a few words at the pointer ("Instead of “post office”", "Says it: shy"). On the stage it is there already.
- **In the script** a picture or a sound lands between lines, or on a chip of its kind, whose settings stay, except
  those about the file itself: where a music loops, what a picture still has to show. The ends of a chip are the places
  beside it. Somebody dropped on a line says it, a voice is its voice, a variable among words is its value. Held at the
  edge, the script moves on.
- **On the stage** somebody comes in where they are let go, and so does a prop, a picture is behind everyone, and a sound
  comes with the line. A variable has nothing to do there, and says so.
- **Escape puts it back.** While something is held, nothing under the pointer answers to it.
- **Somebody's page** shows one of their faces at full height, and all of them beside it. With outfits or poses it shows
  those of one at a time, chosen above them, and a file that is dropped is for the chosen one. The script stays when a
  face was dropped there.
- **Layers** are a list, the topmost first, beside the drawing they make. A layer is dragged up and down in the list, and
  moved on the drawing with the pointer or the arrows; its place is written when it is let go. What it depends on is said
  in a line under its name: "one for each outfit", "only with uniform". What is shown is the look that is chosen above.
- **A PSD file** is dropped where the layers will be, or chosen. What of it could not be taken is said once, with what to
  do about it in the program it was drawn in. A name that is changed here is kept when the file is read again.
- **Their face beside the words** is cut out of the picture with three sliders, next to the cut itself, or it is files of
  their own. The stage shows it at once in the dialogue box.
- **The glossary** stands under the notes, as pages of the same kind: both are written to be looked up. A note is for the
  writer and an entry is for the player, so each has its own heading and its own button.
- **Files** from the computer are dropped on the group they belong to; texts on the notes, as pages.

## The script

What is read stands on the page in the size of a book; what is staged stands beside it, small.

- **Lines.** Who speaks stands before the line, in one line with the face they show. A narrator's line has nobody.
- **Chips.** Staging is a row of chips: a small picture, a color or a sign, and a few words ("post office", "Rin
  smile"). Cards that follow each other in the file share a row. A dashed edge says that the file is still missing, a
  red one that something is not right. What is written in the file shows in a tooltip.
- **What leads the story is a sentence**, on a line of its own: "If affection.rin is at least 2", "Goes on at “The Hill
  at Dusk”". Lines that are there only sometimes stay in the column of all others, beside a line in the margin that shows
  how far that goes. Only the sentences of a condition within a condition stand in.
  A part that is called says that the story comes back: "Plays “The weather”, and comes back". Its sign is the one that
  the story map has for the same way.
- **Choices.** An option is its words, and below them where it leads, what it changes, when it is there, and whether it is
  taken when the time is over. The time belongs to the whole choice; its field is in the details of every option, since an
  option is what one can choose.
- **Directives of the game's own** are chips and forms as all others, under the name the game gave them. They are defined
  in `directives.yaml`, in the writer's own editor: Studio shows what they do and takes in every change.
- **Marks inside a line.** What is read there (a name, a reading, a word of the glossary) has a ground; a pause or a sound
  has none. Neither touches the words around it. Bold and slanted words look it. The bar over selected words offers a font once the theme names one, and an
  explanation once there is a glossary, so that it stays short.
- **One form.** What is chosen has its form in the details below the stage, and only there. Without the stage it opens
  beside the chip. A condition is made of a variable, how it is compared and with what. What cannot be said that way is
  written as text, and stays as it was written.

## The stage

While it stands still, what is on the stage is there to be changed. While it plays, a press is one in the game.

- **What can be pressed says so**: a dashed edge and its name come up under the pointer and with the keyboard's focus.
  The edge stays while it is being changed. Nothing is drawn on the picture otherwise.
- **A character** opens their faces, as pictures, what they can wear, and the script's named places. Dragged, they go
  where they are let go.
- **A prop** opens its size, and leaves from there. It is dragged as a character is.
- **The picture behind everyone** opens the backgrounds and the event pictures. A name that nothing has yet can be
  chosen too: a storyboard stands in for it.
- **The words** are typed over where they stand, in the game's own font and size, with their tags. What keeps them out
  of the script is said there.
- **The transport** is one row right under the picture: from the start of the part, back, play, on, and which of the
  part's lines this is. Sound, the safe area and the full screen are at its other end.
- **From this line on.** A change goes into the staging right before the line, or a new chip there. Its popup stays open,
  so that several can be tried, and each is on the stage at once.

## Movements

A movement is a file, and here it is drawn: how somebody nods, how a lamp swings. It opens below the script and the stage,
from the card that calls it or from the assets, and closes by itself with neither.

- **A lane for each thing that changes**, all of them there from the start: sideways, up and down, size, turn, opacity,
  color. The camera has the first three. The values are said in percent and degrees, as they are read, and the file has
  what it had.
- **A key is a diamond** on its lane, at its time. The one that is chosen has its value, its time and its pace at the
  right. The plus of a lane makes one where the line is, with the value the lane has there, so that nothing jumps.
- **The line is the moment the stage shows.** On the ruler and the lanes it goes with the pointer, and it goes to a key
  that is chosen or dragged: what is changed is what is seen. It shows with less motion as well, since it stands still.
- **Shown on** says who shows it. Opened from a card it is whoever the card moves, as they stood before that line.
- Each change is written to the file when the pointer lets go, and is taken back by Ctrl+Z as all else.

A page fits its room. The script is never wider than 864 points and stands in the middle of its pane, so that its lines
stay readable without the stage; below 460 its speakers stand over their lines. Below 560 the two sides of a page of
notes stand one above the other.

## Playing

Play is at once: the game opens in Studio's window, over everything else, which waits as it was left. A bar of the same
48 points stays, with the way back at its left. Under it everything is the game's: its theme, its font, its menus, its
keys. It takes in every edit while it is played, and when it is left the caret is at the line the story was at. Its saves
and settings are kept with Studio's own, apart from those of the exported game.

What a game's own TSX does is stood in for there. That runs only in a window of its own, a program that Studio packages
first and that cannot take Studio down with it. The game is played in one place at a time.

## The look

Controls stand at the left, and the rest of the window shows what they change, as players see it. There are five pages.

- **Theme.** A preset is a tile with the game's own picture, its own line in the box, and a small menu, since the colors of
  the menus come with it. What a game has of its own stays whichever is taken. It is named under the tiles, and one button
  leaves it for the preset's; the notice of that has the way back. A value of its own has a way back beside it, too.
- **The dialogue box** has its place, its width and its lines, and a picture in its stead, for the nameplate and the
  choices too. A new picture starts with a likely edge, a quarter of it. The stage beside it shows each at once.
- **The edge of the words** is for a game without a box. An outline is a slider that starts at none, and a shadow is one of
  three. Their colors show once there is something to color, and start as what can be told from the text. With an outline
  the hint about text that is hard to read goes away.
- **Fonts for single words** are pairs of a name and a font. The script says the name, so that a font can be exchanged in one
  place.
- **Fonts for the player** are switches, one for each font but the game's own. **Sounds of the menus** are chosen like
  pictures and say "Silent" until then.
- **Menus** have a small page beside their colors, since the stage never shows one. Until a color is set it shows what
  follows from the others.
- **Fonts** are the files of the game first, then the three every player has. A file is chosen where the font is.
- **Colors** offer those the game has already: the cast's and the theme's. Text that cannot be read on its box, before a
  bright picture or a dark one, is told where it is chosen. It is a hint and stops nothing.
- **Title screen.** The player's own title screen, large beside its controls. Its picture is `assets/bg/title`, its music
  `assets/audio/bgm/title`: that they have to be called so is for Studio to know and not for the writer. A file is dropped
  on it or chosen, or it is a copy of a picture that is in the game. The game's icon is at the foot of the same page.
- **A part of the game's own** (`ui/TitleScreen.tsx`, `ui/DialogueBox.tsx`) is named where its look would be set: what is
  shown here is the player's.
- **The HUD**, the values on screen, take their corner on a small stage, where they will stand.
- **Reading again** is what players can go back to: how much the map in their menu shows and what it leaves out, and what
  is in their gallery. A scene to play again is a name, where it begins and where it ends; the end offers only the parts of
  the scene it begins in. Pictures that share a place are a row of small pictures with a name over them; pressing one opens
  what can be done with it. The music room is a list in the order players see, each piece to be listened to where it is
  named. What it leaves out stands below, with the way back.

## The arrangement

- **The screen is the control.** Title screen, dialogue, choices and menu are each shown with this game's own words and
  pictures, the wide window and an upright one side by side. A part has a frame once the pointer or the focus is on it,
  and is dragged; its sides are pulled for its width. Both windows follow in the same frame.
- **It keeps to an edge.** Dragged near another edge, corner or middle, a part takes that as its own. The nine places are
  below as well, as a small picture of the screen, with the two distances beside them in numbers.
- **What belongs to the part is with it**: its colors, its pictures and its size of letters, so that nobody has to look for
  them on another page.
- **All screens at once** are finished arrangements to begin with. The menu is a drawing, since a window has one theme, and
  that is Studio's.
- **Ctrl+Z works here** and on every other page of forms, a change at a time.

## Languages

- **The numbers** are large where they answer "how much is it", and bars where they are compared: scenes with scenes,
  speakers with speakers. Below the first is that all routes are counted.
- **The table** has a text in a line: who says it, the script, the translation, and a sign for what is left to do. The one
  that is chosen is written in full below, script above translation, and the stage beside it shows where it is said.
- **From one to the next** without the pointer: Ctrl+Enter keeps the text and goes on, with Shift back.
- **What a translation lost**, a variable or a tag, is said under it at once, and stops nothing.
- **Files** go out and come in from the menu of the table. What came back is told in one notice, with what did not fit.
- **Voices** have the same table. Recordings, or a folder of them, are dropped on it, and each finds its line by its name.
  The line that is chosen takes one of any name. What is recorded can be heard there.

## Sharing

Share is a popover, from top to bottom in the order of the questions: what is it (cover, title, version), is it ready, and
for whom.

- **Ready** is said before anything is exported: problems that keep it from being exported, what is worth a look, files that
  are still to be made. Each leads to its list. Only problems of the first kind disable the export.
- **The files of the game** have two switches, for smaller pictures and for all in one file. Each says that nothing is lost,
  or that it is no lock.
- **An export** says what it is for, and into which folder it goes. When it is done it says what is left to do until
  somebody else can play it, what it weighs, the most first, and which files stayed behind, and shows the folder.

## The start screen

- **A cover** is the game's title picture, else its first background, else its title on its theme's stage color with a line
  in its accent. Under it are the title, when it was open last, and the name of its folder; the whole path is in a tooltip.
- **A game whose folder is gone** is a dashed frame that says so. It can be taken off the list. That never deletes a file.
- **Without games** there are three cards: an empty story, the example, a folder that is there already.
- **A new game** is asked for its title, what it begins with, and where it is kept: beside the last one, else with the
  documents. A folder of that name that has something in it is told before, not after.

## The story map

A card is a part of the story (a label), 232 × 236. On top, as wide as the stage, is what is behind everyone when the
part begins: its own background or event picture, else the one it is reached with, on the shortest way from the start. A
picture still to be made says what it will show, as on the stage. On the picture stand the signs below, each with its
words. Under it are the title, the first thing that is said, with who says it, and the scene with how many lines there are.

A line is every way from one card to another, and the words on it are what the reader chooses, on two lines at most. Cards
stand in columns from the start to the endings; what nothing leads to stands below, and lines between the two pass in the
room between them, not behind cards.

Below a zoom of 70 % small text cannot be read. A card is then its picture, the signs without words and its title in
`text-title`, and the lines have no words. The map opens with the whole story in view, as long as such a title can be
read (45 %). What a card is called for a screen reader is the same at every zoom.

| Sign | Says |
|---|---|
| Play, in the accent | The story starts here |
| Flag, green | An ending |
| Triangle in `warning` | Nothing leads here (then the edge is dashed too), or the story just stops |
| Triangle in `destructive` | A label it leads to is missing |
| Braces before the words | Only if something is true; a line that needs it always is dashed |
| A round arrow before the words | The part is called: the story comes back from it |

The map fills the window, and what belongs to it floats above: how much there is of the story at the top left, and at the
bottom right the zoom, the whole story, and the way back to columns after cards were moved.

A double click or Enter opens a part in the script. Its menu does too, plays the game from there, and leads on to the
parts after it. Where cards were put by hand is kept in `.cache/flow-layout.json`. The script knows nothing of it.

## Scale

| Step | Points | Use |
|---|---|---|
| `text-note` | 13 | The status bar, small tabs, labels, hints, details |
| `text-body` | 15 | Controls, rows, forms, the source |
| `text-lead` | 17 | Titles of sections and dialogs, pages of notes |
| `text-script` | 17 on 28 | The script |
| `text-heading` | 20 | Titles in the script |
| `text-title` | 26 | The name of a character, the start screen, parts of the story map from afar |

They are defined in `nsh.json` and are the only ones. The stage is no part of this: there the player's own scale holds.

Tiles of a list are two in a row, faces three, and one more where the list is drawn wide. Rows with a second line are as
high as both.

Buttons are 32 (`sm`), 36 (`md`) or 44 (`lg`) points high, fields and rows of lists 36, rows of menus 32, headings of
panels 48, rows of tabs and the transport 44, the status bar 26. Icon buttons are 28 or 32. Space is 4, 6, 8, 12, 16, 24. One button of a screen is
`primary`; beside the bar's Play that is what an empty page asks for.

## Tokens

`theme.json` has them for light and dark. Screens name roles, never colors; the game's own colors (characters, presets,
swatches) are data and come through `style`.

| Token | Role |
|---|---|
| `background` | The bar, the status bar, and what stands beside a page: the drawer, the parts of the Bible |
| `panel` | Lists, pages, the stage's side, the ground of the story map |
| `card`, `popover`, `field` | Cards, what floats, what is typed in |
| `muted` | Chips, and marks that are read in a line |
| `track`, `raised` | What tabs lie on, and the one that is open |
| `foreground`, `muted-foreground`, `faint` | Text, its labels, its details |
| `border`, `input` | Hairlines, edges of controls |
| `hover`, `press` | Washes over any surface |
| `selected` | The wash of what is open: in a list, in the status bar |
| `chosen` | The wash, of the accent, of what is chosen among cards, or where a file would land |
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
`Switch`, `Select`, `Suggest` (one of a list, or what is typed), `ColorInput` (with the colors the game has), `Choose` and
`Choice` (cards, one of which is taken by how it looks), `Tabs`, `Menu`, `ContextMenu`, `Popover`, `Dialog`, `Tooltip`,
`Toaster`, and for panels `Heading`, `Section`, `Sheet`, `Field`, `Row`, `Empty`, and `Table` for what goes on for hundreds of
lines. A command of a menu can have commands of its own, one level deep. Each wraps its counterpart in `nsh/base`.
Icons are one family, drawn on 24 points with a stroke of 1.8 and round ends.

A field shows what changes elsewhere at once, also while the caret is in it. Only what was typed there is not overwritten.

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
| Workspace, editor mode, a tab changes | The mark slides to the new one, and what it opens is there at once | At once |
| Part of the Bible, list, stage, drawer changes | None: it is there at once | |
| The stage fills the screen, and is left | None: it is there at once | |
| The place, a count or what is saved changes in the status bar | None: the digits keep their width, so nothing beside them moves | |
| Switch turns | Thumb slides, base | At once |
| The story map is dragged, a card on it | Follows the pointer, and the lines follow the card | Same |
| The story map scrolls, zooms by a notch | Glides there around the pointer, fast; a touchpad moves it directly | At once |
| The story map goes to a part, shows everything | Travels there, base | At once |
| Cards change between near and far | None: they are there at once | |
| Cards find new places | Slide there with their lines, base | At once |
| A card or a line is chosen | Its edge and its lines take the accent, fast | Same |
| Notice comes, goes | Up 12 points and in, base; out, it fades | At once |
| Panes are resized | Follow the pointer | Same |
| A block of the script is dragged | A copy of its words at the pointer, a line where it lands | Same |
| A chip is dragged | Its words at the pointer, a bar where it lands among the others | Same |
| A chip is chosen | Its edge takes the accent, fast; its form is there at once | Same |
| Files are dragged over a card | The card takes the accent, fast | Same |
| A preset, a corner, a beginning is chosen | Its edge and its wash, fast; the stage has it at once | Same |
| A color of the game is pressed | It gives a little, fast | Stays as it is |
| The pointer comes to a game on the start screen | Its wash, and the button that takes it off the list, fast | Same |
| A page of the look, the start screen, a game opens | None: it is there at once | |
| Something of a list is dragged | Its picture and what it will do at the pointer; the bar, the frame or the stage shows it at once | Same |
| It is held at the edge of the script | The script scrolls, faster nearer to the edge | Same |
| Somebody's page steps aside | None: the script is there at once | |
| A sound is listened to | Its sign and its time change at once | Same |
| A part of a screen, or a layer, is dragged | It follows the pointer and holds on to edges and middles; the upright window follows | Same |
| A finished arrangement is chosen | Its edge and its wash, fast; the screens have it at once | Same |
| A text of the table is chosen | Its row, fast; the text below and the stage are there at once | Same |
| Studio's language changes | None: everything is written anew at once | |
| Somebody is dragged on the stage | They follow the pointer, and hold on to the script's named places | Same |
| The pointer comes to something on the stage | Its edge and its name fade in, fast | Same |
| Something on the stage is changed | None: it is there at once | |
| A movement opens, closes | None: it is there at once | |
| A key, or the line of the timeline, is dragged | Follows the pointer, a key between its neighbors, and the stage follows | Same |
| A key is chosen | It takes the accent, fast | Same |
| A movement is played | The line runs, and the stage with it | Same: it was asked for |
| The rehearsal moves the caret | The script scrolls to it | Same |
| Exporting | A bar that breathes, and what is being done | A still bar |
| The game opens in Studio, and is left | None: it is there at once | |
| Preparing the game's own window | None: a notice says what is being done | |
| The stage | As the player's DESIGN.md | As there |

## Keyboard

| Keys | Do |
|---|---|
| Ctrl+1 to Ctrl+4 | Write, Story Map, Bible, Look |
| Ctrl+B | Shows or hides the drawer beside the script |
| Ctrl+Shift+B | Shows or hides the stage |
| Ctrl+Shift+M | Shows or hides the problems |
| Escape while the stage fills the screen | Brings the rest back |
| Ctrl+K | Find a line, a label, a character, a page |
| Ctrl+S | Save everything |
| Ctrl+B, Ctrl+I while words of a line are selected | Bold, slanted |
| F5, Shift+F5 | Play from the title, from the line at the caret |
| Shift+F5 in the game | Back to Studio. Every other key is the game's |
| Tab, Shift+Tab in the script | Who says the line: first whoever is likely to, then the others, then nobody |
| `/`, `@` in the script | Staging and story, also by the name of a picture, a face or a part; a character's line |
| `(` at the start of a line somebody says, `{` in one | Their faces; a tag |
| Ctrl+Enter in the script, Enter on a chip | Into the form of what the caret is on |
| Escape in that form | Back to the script |
| Left, Right on a chip | To the next one; Up and Down leave the row |
| Shift+Enter on a chip, or just writing | A line below it |
| Alt+Up, Alt+Down in the script | Move the block, past a whole row of chips |
| Alt+Left, Alt+Right on a chip | Move it in its row |
| Escape, then Tab in the script | On to what comes after it |
| Arrows on the story map | To the part in that direction; with Alt they move the card |
| Enter on a card or on the words of a line | Opens where it is written |
| Plus, minus, 0 on the story map | Nearer, farther, the whole story |
| Enter on a picture, a face or a sound of a list | Puts it in at the line on the stage |
| Shift+F10 on something of a list | All that can be done with it |
| Escape while something is dragged | Puts it back |
| Space on the stage | On |
| Page Down, Page Up on the stage and on what is on it | On, and back |
| Enter on somebody, on the picture or on the words | Changes them |
| Arrows on somebody on the stage | Move them by a hundredth, with Shift by five |
| Enter, Escape in the words on the stage | Keeps them, leaves them as they were. Shift+Enter breaks the line |
| Arrows on presets, corners, beginnings | Take the next one; together they are one stop of Tab |
| Arrows, Home, End on the ruler of a movement | Move its line by 50 ms, with Shift by 10. Space plays |
| Arrows, Delete on a key of a movement | Move it by 50 ms, with Shift by 10; remove it |
| Shift+F10 on a game of the start screen | Open it, show its folder, take it off the list |
| Ctrl+Enter, Ctrl+Shift+Enter in the translations | On to the next text, back to the one before |
| Arrows on a part of a screen, or on a layer | Move it by a point, with Shift by ten |
| Ctrl+Z, Ctrl+Shift+Z outside of a field | Takes the last change to the script, or on a page of forms the last one there, back, and does it again |

Ctrl is Command on a Mac. Everything else is also a stop of Tab, and says its name and state to a screen reader.

## Words

Studio speaks English, Simplified Chinese and Japanese: the computer's language, or the one chosen on the start screen or
in the game's menu. The words of the player on the stage follow it; the game's own do not.

- The code has the English words, in `t("…")` where they are shown, `tn` for a number of things, and `w` in tables of the
  code that something shows with `t` later. `words/<language>.json` has the others by the English ones.
- A sentence is one text with `%{names}` in it. Pieces of a sentence are not joined: elsewhere they stand in another order.
- `tests/words.test.ts` fails on a text that is not in the tables, on words that go past them, and on what no code uses.
  `tests/tongues.test.tsx` walks through Studio in Chinese and looks for what is left in English.
- What the engine finds wrong with a script, and the names of directives in the source, are in English everywhere.
- Words are longer or shorter elsewhere: what holds them takes their width, and none is cut off.

Buttons say what they do ("Export for Web"), and a message says what happened and what is left to do. A notice goes by
itself, unless it offers something or says what still goes on: then it stays until it is answered or no longer true. The
files' own words (`@show`, `label`) are used where the writer will meet them in the source, and plain ones elsewhere.

An empty page says what belongs there, and has the button that makes the first one. A list beside such a page only says in
a line what it will be for: one screen asks for one thing. Where nothing is wrong, the next thing to do is offered instead.
