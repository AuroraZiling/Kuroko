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
  done from anywhere: the search, Export and Play, with the drawer's switch before them while the script is open. It is
  the only way from one part of the game to another. The workspaces leave the middle before they come under a button.
- **The workspace**, all the rest: panes side by side. The lines between them can be dragged; drawer and stage can be
  hidden. Sizes and what is hidden are kept.
- **Three arrangements** of Write are kept in one menu beside the switch of the stage. *Writing* gives the script the room,
  with a small stage. *Rehearsal* gives it to the stage. *Focus* is the page alone, and has a button that brings back what was
  there before. Each keeps its own widths. What is at the caret stays at the height it had, and the caret in its place.
- **A window without room for them** never changes what is kept: with more room everything is as it was. Panes that keep
  their size give way first, as far as each can. A translation that has no room for the stage above it has the text first,
  and the stage when it is asked for. The page and its state stay in the window in any case.
- **The status bar**, 26 points: how many problems there are, how many assets are missing and how many files wait for a
  decision, the line on the stage, and whether everything is saved. Each of these is said here and nowhere else.

| Workspace | Beside the page | Page | Stage |
|---|---|---|---|
| Write | The drawer: Outline, Cast or Assets | The script | The rehearsal, and the details below it |
| Story Map | | The map, from edge to edge | |
| Bible | The parts of the game by name, and a list where a part has pages | One character, one note, the pictures, the sounds, the variables, the languages, or the list of what is gone through in one | For a language: the rehearsal, and below it the text or the recording that is open |
| Look | The controls: theme, title screen, arrangement, HUD, reading again | | What is being set, large |

**The drawer** has what a writer reaches for while writing: the scenes and their labels, the faces of the cast, and
pictures and sounds. **The Bible** is where the same things are made and looked after. It has three groups: the story
(Cast, Notes), the media (Pictures, Sound) and the system (Variables, Languages).

**The outline** has the titles of the scenes in a heavier face and the parts of the open one below it, lower and quieter,
on a line that hangs from their scene. The triangle that is beside the line on the stage is here at the part the caret is
in, and that row is the only one that is open. How many lines there are stands in a column of its own at the end; a sign, for
the start, an ending or something that is wrong, comes before it and moves no number. No sign keeps room where there is
none, and what is a scene needs no icon: the room is for the title. One without enough for all of it says it in a tooltip.

**The way back.** Whatever leads somewhere else, a press on a name, a search, another workspace, can be gone back from, and
forward again: to the caret, what was selected, the editor and how far the page was scrolled. Typing, resting on something and
the arrow keys lead nowhere. A game opens where it was closed, in the editor it was closed in. That is kept on this computer
and never in the game, with no word of the script in it. Where something is gone by then, only that falls back, to what it was
a part of. To come back writes nothing and plays nothing.

**Beside the script** up to three things can stay to be read: somebody, a word of the glossary, a page of the notes. They
are a column where the script has 900 points, and otherwise a strip above it. They are read there and changed in the Bible.

**The stage is never dark** while the game can be read. Before a caret is anywhere it shows the first line of the open scene. Where a line has no
picture behind it, a storyboard says so. Where no player sees the line as it is here, the row under the stage says
"Forced preview", and why if that is known: the conditions of the line are not met, or nothing leads there. The second is
said only of a part that no way of the story map reaches. A narrow stage has the first word, and the rest in a tooltip.

**The details below the stage** are the form of what the caret is on, and then what is on the stage: who speaks, who
stands where with which face, the picture behind them and how it came. That part is there whatever the caret is on. Below a
form it is one row that says who is where and before what, until it is opened. Nothing is asked for twice: what the form
above has, who speaks, how they look, which picture, is not in it again. A narrator before whom nobody stands is one row. What
is left of the room below stays empty.

In a form, what there is none of takes one row: a name, "Always there", and the button that begins one. In a narrow pane
the button stands below.

**A fold** keeps what is seldom changed: the other settings of a card, when an option is off, the time of a whole choice. Its
row says what in it is not as usual, so that nobody opens it to find out. Whether it is open is kept, for each kind of form.

**What to look at** is a drawer at the foot of the window. It is closed until a count of the status bar is pressed, and
shows what is wrong, or else the assets that are missing. Missing assets are no problem and are not counted as one. A
movement that is being drawn has the same place. Whoever asks for the problems sees them there, with the way back to the
movement, which is as it was left: its key, its line.

Without a game there is the start screen: the games of before by their covers, and the example, to be played or to begin with.

## The finder

Ctrl+K finds everything the game is made of, by its name as it is written or as it is read, and what is said in it, saved or
not. `@` is for somebody, `#` for a part of the story, `>` for a command, `?` for the keys.

- **To look is not to go.** Pictures are seen and sounds are heard in the list. Only Enter leads somewhere, and the last row
  says where.
- **It is there as it was left**, words and row, when it is opened again.
- **A command is one thing** in the menus, on the right button of the mouse, under its keys and here: the same name, the same
  keys, and off in the same places. What is off here cannot be done from here either.
- **What Studio has to say about itself it says once**, in the moment it is of use: at the first jump that there is a way
  back, at the first paste with names in it that they can be read as dialogue. There is no tour.

## The library

Cast, pictures, sound and variables are what the story is made of, and everything there goes into the script or onto the
stage the same way, from the drawer and from the Bible: it is dragged there, or put in with its button. A page of the Bible
steps aside for the script while something is dragged out of it.

- **A press only shows.** A picture or a face opens large beside the list, a sound is heard, a variable tries a value.
  Nothing is written by looking, and one after the other can be looked at.
- **The preview** is the same from the drawer, the Bible, a card of the script and what a field offers: Space, a double
  press or its sign opens it. It has the whole picture, what the stage leaves out of it, its real size, and another one
  beside it to compare. *On the stage* puts it into a copy of what is there now. A video waits on its first picture,
  somebody has their other expressions below them, and a mask or a movement is played once. A file that cannot be shown
  says why, and what to do about it. The button at its foot is the one of the list. Closing it leaves the list, the
  caret and the script as they were.
- **A sound that plays has a strip** at the foot of the pane it was asked for in: pause, stop, where it is, whether it
  repeats, how loud. The strip stays when the list below it shows something else, and goes with the pane. Music shows where
  it loops and plays the seam; a voice says whose line it is, and leads on to the next.
- **What is listed** is chosen in one menu: everything, what this scene uses, what nothing uses, what is still to be made,
  what is pinned or came lately, its order, and pictures or lines. It is kept for each game on this computer. A list, its
  numbers and "nothing" speak of the same things, and what is not listed any more is not chosen either.
- **Several are chosen** with Ctrl and Shift, for what is done with files. None of them is large meanwhile.
- **One place, or the file.** *Insert* and *Replace* change the line at the caret. *Replace its file*, *Rename* and
  *Remove* are for the whole game: they say every place first, and what they cannot know, such as a name with a variable
  in it. They are one step, and Undo has all of it back, unless somebody else changed one of the files since.
- **Files that come in** say what the script will call them before anything is copied. Where there is one of that name the
  writer keeps both, replaces it or leaves it out; both pictures are beside each other. *Add* never replaces.
- **The button says what it does, and where**: *Insert*, before which line, or *Replace*, instead of what. It is on whatever
  the pointer or the keyboard is on, and in the large picture. Where nothing would change it says so and is off. For the
  keyboard Enter is that button.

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
- **Somebody's page** has them at full height at the left, where they stay while the rest moves past: who they are first,
  then their expressions, their wardrobe, and how they are drawn. With outfits or poses it shows those of one at a time,
  chosen under the figure, and a file that is dropped is for the chosen one. The script stays when a face was dropped there.
- **A face is shown from near.** In a small tile it is cut out of the picture, where the one beside the words is cut or where
  a face usually is: expressions are told apart by eyes and mouth. Where there are more than twelve they can be searched, and
  more than nine people as well.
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

- **Lines.** Who speaks stands before the line, in one line with the face they show, and above it where the page is narrower
  than 640. A narrator's line has nobody.
- **The margin** at the left has the handle of a block, a small triangle, in the accent, at the line that the stage shows, and, between two
  blocks, a plus: it opens everything that can stand there, with a search. The triangle is there whatever has the keyboard, and
  is the bar at the line's number in the source.
- **What to put in** is found by its name in the writer's language, or the name of its directive. After `/` the staging and the
  ways of the story come first, after `@` the cast. Pictures show themselves there and faces theirs, a sound has its button, and Alt+Enter looks at what the menu is at.
  What was written last comes first. Nothing is written until something is taken; Escape leaves it all as it was.
- **Text from elsewhere** is pasted as it is. "Paste as dialogue" is another command: it reads who speaks, with a colon of
  either width, and shows what comes of it before anything does. Who is in the cast, or speaks more than once, is taken for
  somebody; every other word before a colon stays among the words until the writer says who it is, one of the cast or somebody
  new. Marks, tags, directives and lines that are script already stay what they are. An identity that the game has already
  does not come twice. The lines and the characters that come with them are one step, and go together.
- **Lines that are chosen together** are given to somebody, get a face, or become dialogue or the options of a choice. What
  makes something else of them shows it first, in the same dialog.
- **What the script speaks of** is told where the pointer rests on it, or under Ctrl+Shift+I: who somebody is, what a word
  means. The caret, what is selected and an input method are left alone. It has two ways on: to keep it beside the script,
  and to open it in the Bible. Where the game knows nothing of it, it can be made there, by that name.
- **A variable is said where the caret was**, from the drawer and from the Bible alike. Where that line is another one by
  now nothing is written: Studio says so, and leads there.
- **Chips.** Staging is a row of chips: a small picture, a color or a sign, and a few words ("post office", "Rin
  smile"). Cards that follow each other in the file share a row. Of more than five the first four are shown, and those that
  are missing or wrong; the others are behind their number. A dashed edge says that the file is still missing, a
  red one that something is not right. What is written in the file shows in a tooltip.
- **What leads the story is a sentence**, on a line of its own: "If affection.rin is at least 2", "Goes on at “The Hill
  at Dusk”". Lines that are there only sometimes stay in the column of all others, beside a line in the margin that shows
  how far that goes. Only the sentences of a condition within a condition stand in. Where it ends stands what ends there:
  "End if affection.rin is at least 2".
  A part that is called says that the story comes back: "Plays “The weather”, and comes back". Its sign is the one that
  the story map has for the same way.
- **Choices.** An option is its words, and below them where it leads, what it changes, when it is there, and whether it is
  taken when the time is over. The time belongs to the whole choice; its field is in the details of every option, since an
  option is what one can choose. "Add an option" is always at one place, below the last.
- **Directives of the game's own** are chips and forms as all others, under the name the game gave them. They are defined
  in `directives.yaml`, in the writer's own editor: Studio shows what they do and takes in every change.
- **A screen of the game's own** has the name the game gives it, in the script, in the menus and over its form; a call by its
  identity is only for one that has none. Its form asks for each value in the game's words, with the control that fits it:
  the same choosers, previews and sounds as everywhere. What a script seldom gives is under "More".
- **How a value is given** is one of three, and the three dots beside it say which: a fixed one, what a variable holds, or worked
  out from others. A calculation is text, as it was written; Studio never puts its result in its place. Only what is
  changed is written, and what was left out stays left out until something is chosen.
- **Simulate result** stands below, on the card itself: what the screen can answer, by name. The stage goes on with it, the
  card says which variables are others by then, and the caret stays, so that the next answer is one press away. "Back to the
  call" leaves it. No file, no save and no profile hears of it.
- **Where each answer leads** is a table between the two: an answer, and the part of the story it goes on at; below them what
  happens with any other. It is the `@if` after the call and nothing beside it, so that what is changed in the script by
  hand is changed in the table. Only the row that is changed is written. A condition that asks for more than one answer is
  shown in words, with the way to its line, and is never taken apart. Lines of its own are counted, and asked about before
  they go. A new answer is declared with its branch, and a new variable with the call that fills it: one step back each.
- **The answers themselves** are a list behind "Edit answers…": what comes back, what writers call it, and the usual one first.
  An answer that is a record has the record's title.
- **A record of the game's content** is chosen by its title and picture. The words under the field say that other places
  share it. Beside the field are the two other things that can be meant: the book edits the record for every place, the plus
  makes another. A name that nothing has begins a new one. What has gone since the list was opened is not written.
- **Marks inside a line.** What is read there (a name, a reading, a word of the glossary) has a ground; a pause or a sound
  has none. Neither touches the words around it. Bold and slanted words look it. The bar over selected words offers a font once the theme names one, and an
  explanation once there is a glossary, so that it stays short.
- **One form.** What is chosen has its form in the details below the stage, and only there. Without the stage it opens
  beside the chip, above it or below it, where there is more room, and never larger than that. It is gone from there once the stage is back. A condition is made of a variable, how it is compared and with what. What cannot be said that way is
  written as text, and stays as it was written. Below it stands whether it holds at the line on the stage, as the engine
  would have it. What cannot be told is said to be that, and not to be false.
- **A variable** shows what it is at that line, every place that reads or changes it, and which conditions hold with another
  value, which no file hears of. A new name is written wherever it is clear that the variable is meant; how many lines that is,
  and how many stay as they are, is said before. To remove one that is used is asked first. Each is one step.

## The stage

While it stands still, what is on the stage is there to be changed. While it plays, a press is one in the game.

**What is changed is what stands beside it.** Beside the script a press on the stage changes the script. Beside a
translation it opens the translation of that very line, by its id; a line that the list leaves out is shown to be read,
with the reason and the way to it, and no filter is dropped and no other line taken. Beside the voices and the look the
stage is only looked at. There, "Edit in Write" opens the script at the same line. Something dropped out of a list goes
into the script from anywhere: that is what it was dragged for.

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
  part's lines this is. Sound, the safe area and the full screen are at its other end, after the way to the script where
  the script is not beside it. The full screen ends with whatever leads somewhere else: another workspace, the problems, a
  stage that is hidden.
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
stay readable without the stage. Below 560 the two sides of a page of
notes stand one above the other.

## Playing

Play is at once: the game opens in Studio's window, over everything else, which waits as it was left. A bar of the same
48 points stays, with the way back at its left. Under it everything is the game's: its theme, its font, its menus, its
keys. It takes in every edit while it is played, and when it is left the caret is at the line the story was at. Its saves
and settings are kept with Studio's own, apart from those of the exported game.

What a game's own TSX does is stood in for there. That runs only in a window of its own, a program that Studio packages
first and that cannot take Studio down with it. The game is played in one place at a time.

The two are the two halves of the menu beside Play, each with what it is and how long it takes to open, and with the line the
story would begin at. The status bar says when it is the window that is opening, or in which the game plays.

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
  Whatever it is, it is tried first: with the title, the menu and the colors of the game, beside how it is now. It is
  copied by the button that says so; Escape, another page or closing the game leaves everything as it was.
- **A part of the game's own** (`ui/TitleScreen.tsx`, `ui/DialogueBox.tsx`) is named where its look would be set: what is
  shown here is the player's.
- **The HUD**, the values on screen, take their corner on a small stage, where they will stand. Each reads a variable or is
  worked out from some, as the values of a screen are. It only shows: nothing here can change what it reads.
- **Reading again** is what players can go back to: how much the map in their menu shows and what it leaves out, and what
  is in their gallery. A scene to play again is a name, where it begins and where it ends; the end offers only the parts of
  the scene it begins in. Pictures that share a place are a row of small pictures with a name over them; pressing one opens
  what can be done with it. The music room is a list in the order players see, each piece to be listened to where it is
  named. What it leaves out stands below, with the way back.

## The arrangement

- **The screen is the control.** Title screen, dialogue, choices and menu are each shown with this game's own words and
  pictures, the wide window and an upright one side by side, or one of them with all the room. They fit the pane, or are as
  large as players have them. A part has a frame once it is chosen or the pointer is on it, outside of what it frames; it is
  dragged, and its sides are pulled for its width. Both windows follow in the same frame.
- **The pictures are as large as they fit.** Where both beside each other leave room above and below, each has the way to
  itself alone under it, "Wide, larger". Nothing is ever cut or stretched, and no way of looking writes anything.
- **Either window moves it.** They share one arrangement: what is moved in the upright one is kept in the measure of the wide
  one, and a direction it was not moved in stays as it was. The box and the width of the choices are the player's there. Such
  a part is chosen there like any other; its frame is dashed, and the line below says why it stays.
- **The picture and the form are one choice.** A part that is pressed in either window has its values beside it, and the
  form comes into view; one that is chosen in the form has its frame.
- **It keeps to an edge.** Dragged near another edge, corner or middle, a part takes that as its own. The nine places are
  in the form as well, as a small picture of the screen, with the two distances below them in numbers.
- **It holds on** to the middle of the window and to the sides and middles of the other parts, with a line where it does. The
  magnet turns that off. The arrow keys are never caught.
- **Only what players see** is a switch: no frame, no handle, nothing to move.
- **A form reads from the outside in**: place with its two distances, width, letters, color, and what is behind it, with a
  line between them. All names stand in one column, all values in the next, and the ways back in the last. A value of this
  game's own has a dot at its name, which is darker, and the way back at its end; one without them is the player's or the
  preset's. Each is let go of by itself, and with a place its distances.
- **What belongs to the part is with it**: its colors, its pictures and its size of letters, so that nobody has to look for
  them on another page.
- **All screens at once** are finished arrangements to begin with. The menu is a drawing, since a window has one theme, and
  that is Studio's.
- **Ctrl+Z works here** and on every other page of forms, a change at a time. In the look it is the last change, in
  whichever file it is: the theme, or what players can go back to. What another program wrote since stays, and a notice
  says so.

## Content of the game's own screens

- **It has its place in the Bible**, under "Story", by the name the game gives it. There is no such row in a game whose
  screens declare none.
- **A list and a page.** The list is in the order players see, with what is moved by its menu; the page has the fields in
  the game's words, then the same texts in each other language, then every place that names the record.
- **Shared or here** is said before anything is changed: above the fields how many places a change reaches. "Use here" is
  for the card at the caret of the script, and writes nothing but that. It is there only where a screen asks for one record.
- **The id** stands small under the title. A new one follows the title until somebody writes it; after that no title and no
  order changes it. Another id is its own step, and says first which places are changed with it.
- **What is not known is said.** Screens that show the whole collection stand apart from the places that name a record.
- **A file that cannot be read** stays in the list with the line that is wrong, and is left as it is.

## Languages

- **All languages** come first, each with how much is translated and recorded, which is the way into it. Below them is how
  much there is to read: large where it answers "how much is it", bars where scenes or speakers are compared.
- **One language** has a line above its list: the way back to all of them, which one it is, with the others a press away,
  and its texts or its voices. In a narrow list the way back is an arrow, so that the name is never cut.
- **The list** has a text in a line, and before each the sign for what is left to do, always in the same place: then who
  says it, and the script. Where there is room for it, the translation is there as well.
- **The one that is open** is beside the list in full: the stage with where it is said, then the script, then the
  translation to be written. Which of how many it is stands above it, with the way up and down. In a low window the text
  has all the room, and the stage comes over it when it is asked for. What is open and what is looked for stay with either,
  and whether the stage is there is not what it is for the script.
- **An empty list says why**: nothing has the words that are looked for (and whether another filter would), nothing is of
  that kind, or everything is translated and nothing is wrong.
- **From one to the next** without the pointer: Ctrl+Enter keeps the text and goes on, with Shift back.
- **A text that could not be kept** stays in its field, with the keyboard in it. Nothing goes on to the next one before it is. Where
  the whole file cannot be read there is no field: the page says that what was typed waits, and it is typed again, with the keyboard
  in it, as soon as the file can be read.
- **What a translation lost**, a variable or a tag, is said under it at once, and stops nothing.
- **Files** go out and come in from the menu of the list. What came back is told in one notice, with what did not fit.
- **Voices** have the same list, of one speaker at a time. Recordings, or a folder of them, are dropped on it, and each finds
  its line by its name. The line that is open takes one of any name. What is recorded can be heard there.

## Exporting

Export is a popover, from top to bottom in the order of the questions: what is it (cover, title, version), is it ready, and
for whom.

- **Ready** is said before anything is exported: problems that keep it from being exported, what is worth a look, files that
  are still to be made. Each leads to its list. Only problems of the first kind disable the export.
- **The files of the game** have two switches, for smaller pictures and for all in one file. Each says that nothing is lost,
  or that it is no lock.
- **An export** says what it is for, and into which folder it goes. When it is done it says what is left to do until
  somebody else can play it, what it weighs, the most first, and which files stayed behind, and shows the folder.

## The start screen

- **The name** has the triangle of the script beside it, large and in the accent, out in the margin as it is on the page. It
  is the one place where Studio shows itself: everywhere else the game does.
- **A cover** is the game's title picture, else its first background, else its title on its theme's stage color with a line
  in its accent. Under it are the title, when it was open last, and the name of its folder; the whole path is in a tooltip.
- **A game whose folder is gone** is a dashed frame that says so. It can be taken off the list. That never deletes a file.
- **Open a folder and New game** are at the top, whether there are games or not. A folder can be dropped on the window too.
- **The example** is a card with its own cover: large while there are no games, small below them later. *Play sample* plays
  it as it is, from a copy that is gone afterwards. It asks for nothing, makes no game and is not among the recent ones.
  *Create from example* asks what a new game is asked, and makes one that is the writer's. The bar over the played
  example has that button as well.
- **A new game** is asked for its title, what it begins with, and where it is kept: beside the last one, else with the
  documents. A folder of that name that has something in it is told before, not after.
- **An empty game** has three first steps over its page: write a line, add a picture, play from here. Each is a button that
  does it or leads there, and is ticked off by what the game has, however it came there. None waits for the one before. The
  strip goes when all is done, or when it is sent away, and does not come back. The example has none.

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
| A branch before the words | Only if something is true; a line that needs it always is dashed |
| A round arrow before the words | The part is called: the story comes back from it |

The map fills the window, and what belongs to it floats above. At the top left a part is looked for: by its words, those of
its choices and of its endings, or among the endings, what nothing leads to and what leads nowhere, each with how many
there are. What is not found fades, Enter goes through what is, and the caret stays where it is in the script. At the
bottom right are the zoom, the whole story, the part the caret is in, every scene as one card, and the way back to columns
after cards were moved.

**The way through a part** is told beside the map as soon as somebody chooses the part or one of its lines, and not
because the caret is there. It says at any zoom what the lines cannot say from afar: what is chosen, if what is true, what
that sets, and where it leads, then where the story comes from. Below 70 % each line has a number that the way has too. A
press on a way goes on to the part at its other end, so an ending can be found without coming nearer. The part and what it
leads to move beside the panel, as far as there is room. A card that is pressed may be pressed again to open it, so all of
this waits for 240 ms.

**A scene can be one card:** a pile, with the title of the scene, how many parts and lines it has, and all of its endings.
Only the ways out of the scene are left. It has a place of its own, and its parts are where they were when they are back.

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

Buttons are 32 (`sm`), 36 (`md`) or 44 (`lg`) points high, fields and rows of lists 36, the parts below a row 32, rows of menus 32, headings of
panels 48, the transport 44, rows of tabs 36, the status bar 26. Icon buttons are 28 or 32. Space is 4, 6, 8, 12, 16, 24. One button of a screen is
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
`Choice` (cards, one of which is taken by how it looks), `Several` (any of a few), `Tabs`, `Fold` (a row that opens what is seldom needed), `Menu`, `ContextMenu`, `Popover`, `Dialog`, `Tooltip`,
`Toaster`, and for panels `Heading`, `Section`, `Sheet`, `Field`, `Row`, `Empty`, and `Table` for what goes on for hundreds of
lines. A command of a menu can have commands of its own, one level deep. Each wraps its counterpart in `nsh/base`.
Icons are one family, drawn on 24 points with a stroke of 1.8 and round ends. Two that stand near each other differ by their
outline and not only inside it: the drawer is a window with its left side filled, the stage one with a picture at the top
right, and the arrangement has no window at all, only a line that is pushed both ways.

`Tabs` have three looks, by what they change. A *line* under the open one is for places: the workspaces, the drawer, the
pages of Look. A *segment* on a track is for two or three ways to see the same thing: Visual and Source, texts and voices.
*Quiet* ones, the open one with an edge, are for the filters of a list.

What is open or chosen never differs by its color alone. A row that is open has an edge around its wash (`OPEN`, `SHUT`),
a card that is chosen a tick beside its title (`ChoiceTitle`), a count whose list is open a line above it. Under the
pointer there is only a wash, and the keyboard has its ring. Red is for what is wrong and for what takes away. An asset that is
still to be made is neither: its edge is dashed, in the color of every other edge.

`Button` has a look for what stands over a game that is played, `over`, which keeps to the tokens no game has.

A field shows what changes elsewhere at once, also while the caret is in it. Only what was typed there is not overwritten.

A list that has nothing in it yet offers to bring something in. One where a search finds nothing (`Unfound`, `searching`)
says so and has the way back to all of it, which gives the keyboard back to the field.

An icon alone always has a tooltip, with its keys where it has some. At the right edge of the window its end is that of the
button. A dialog is never higher than the window: its form is scrolled, and its buttons stay. What takes something away is red and last, and the
file's last version stays in `.cache/recovered`.

## Two versions of a file

What another program writes is taken in by itself, as long as nobody is writing in the same file. Where somebody is, there
are two versions, and Studio decides nothing.

- **The notice** below the bar names the file and what holds until there is a decision: the writer's version is not saved.
  It has two buttons, *Decide later* and *Compare…*, and none that decides: nobody chooses what they have not seen.
- **Later** takes the notice away and nothing else. The status bar says how many files wait. The notice is back as soon as
  the other program writes again, somebody saves everything, or something waits for the file, as closing the game does.
- **The comparison** (`shell/Compare.tsx`) is as large as the preview. At the left, with a red minus, is what is in the
  file; at the right, with a green plus, the version that would replace it. Each head says what there is to know before it is
  chosen: when it was written, that it was deleted, that it is no text, how many problems it has and the first one, and
  whether the stage would stay at the last version that could be read. It has three ways to see the same changes: *Side by
  side*, *In one column*, and *Changes only*, a list whose every row says both versions in full to a screen reader. The one
  that was last used stays.
- **Each decision says what it replaces**, right beside its button, and where the other version goes. The one that keeps what
  was written is the primary one. A decision is about what is shown: when there is a newer version the buttons are off, and a
  strip offers the newest. The same is checked once more on the disk before anything is written.
- **Afterwards** a notice has the path of the other version and a button to look at it. Ctrl+Z takes the decision back.
- **Kept versions**, in the menu of the game, lists all of `.cache/recovered`, the latest first: texts, pictures, sounds and
  videos. One is compared with the file of now in the same window, pictures and videos beside each other, and *Put it back*
  is the one button there. What it replaces is kept in turn.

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
| The comparison goes to another change, or gets a newer version | At once | Same |
| Tooltip | Fades, fast, after a rest of the pointer | Same |
| Workspace, editor mode, a tab changes | The mark slides to the new one, base, and what it opens is there at once | At once |
| The pointer comes to a tab | A fainter line under it, fast; none under the open one | Same |
| Part of the Bible, list, stage, drawer changes | None: it is there at once | |
| The stage fills the screen, and is left | None: it is there at once | |
| The pointer or the keyboard comes to a picture, a sound, a face | Its button fades in, fast | Same |
| A picture or a face is shown large | As a popover; for another one its picture changes in place | At once |
| The preview opens, closes | Fades with its veil; the next one takes the place of the last at once | At once |
| A picture in the preview is dragged, gone nearer to | Follows the pointer; the wheel goes nearer around it | Same |
| A mask or a movement in the preview | Plays once, and again when it is asked for | Same: it was asked for |
| The strip of a sound comes, goes | None: it is there at once, and its line runs with the sound | |
| Several of a list are chosen | Their rows and the line that counts them take the accent, fast | Same |
| A picture or a music is tried on the title screen | None: the title screen has it at once | |
| The stage over a translation is shown, hidden | None: it is there at once, and the text keeps what is typed | |
| The place, a count or what is saved changes in the status bar | None: the digits keep their width, so nothing beside them moves | |
| Another arrangement of Write | None: the panes are there at once, and the line at the caret keeps its height | |
| A fold opens, closes | Its content grows out of its row and its arrow turns, base | At once |
| The stage goes on to another line | The triangle in the margin is there at once | |
| The pointer comes between two blocks | The plus fades in, fast; the line where something will be put with it | Same |
| Switch turns | Thumb slides, base | At once |
| The story map is dragged, a card on it | Follows the pointer, and the lines follow the card | Same |
| The story map scrolls, zooms by a notch | Glides there around the pointer, fast; a touchpad moves it directly | At once |
| The story map goes to a part, shows everything | Travels there, base | At once |
| The way through a part opens | In from its side by 8 points, base; the next part takes its place at once | At once |
| A part is looked for | What is not found fades, fast | Same |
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
| The example is played, and is left | None: it is there at once, and the keyboard is back on its button | |
| A first step is done | Its number becomes a tick, fast, and the next one takes the accent | Same |
| Another part has the caret | None: its row in the outline and the triangle are there at once | |
| Something of a list is dragged | Its picture and what it will do at the pointer; the bar, the frame or the stage shows it at once | Same |
| It is held at the edge of the script | The script scrolls, faster nearer to the edge | Same |
| Somebody's page steps aside | None: the script is there at once | |
| A sound is listened to | Its sign and its time change at once | Same |
| A part of a screen, or a layer, is dragged | It follows the pointer and holds on to edges and middles; the upright window follows | Same |
| A finished arrangement is chosen | Its edge and its wash, fast; the screens have it at once | Same |
| A text or a recording of the list is chosen | Its row, fast; the stage and the text below it are there at once | Same |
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
| Ctrl+Shift+F | The page alone, and back |
| Ctrl+Shift+M | Shows or hides the problems |
| Escape while the stage fills the screen | Brings the rest back. So does every key that leads somewhere else |
| Ctrl+K | Find anything: a line, a part, a character, a page, a picture, a variable, a command |
| Ctrl+Shift+P | Find a command |
| Alt+Left, Alt+Right | Back to where you were, forward again |
| Ctrl+Shift+V | Paste as dialogue |
| Ctrl+Shift+I in the script | Looks up who speaks, or the word at the caret |
| Ctrl+S | Save everything. What waits for a decision says so again |
| Escape in the comparison | Closes it, and nothing is decided |
| Ctrl+B, Ctrl+I while words of a line are selected | Bold, slanted |
| F5, Shift+F5 | Play from the title, from the line at the caret |
| Shift+F5 in the game, and in the example | Back to Studio. Every other key is the game's |
| Tab, Shift+Tab in the script | Who says the line: first whoever is likely to, then the others, then nobody |
| `/`, `@` in the script | Staging and story, also by the name of a picture, a face or a part; a character's line |
| `(` at the start of a line somebody says, `{` in one | Their faces; a tag |
| Ctrl+Enter in the script, Enter on a chip | Into the form of what the caret is on |
| Escape in that form | Back to the script |
| Left, Right on a chip | To the next one; Up and Down leave the row |
| Shift+Enter on a chip, or just writing | A line below it |
| Alt+Up, Alt+Down in the script | Move the block, past a whole row of chips |
| Alt+Left, Alt+Right on a chip | Move it in its row. On one that a search led to they are still the way back |
| Escape, then Tab in the script | On to what comes after it |
| Arrows on the story map | To the part in that direction; with Alt they move the card |
| Enter on a card or on the words of a line | Opens where it is written |
| Plus, minus, 0 on the story map | Nearer, farther, the whole story |
| C on the story map | The part the caret is in |
| Ctrl+F on the story map | Finds a part; Enter goes on to the next one, Escape clears it |
| Escape on the story map | Closes the way through a part, back to its card |
| Enter on a picture, a face, a sound or a variable of a list | Puts it in at the line on the stage, as its button says |
| Space on a picture or a face, on a sound | Shows it large, and closes it; is heard, and stops |
| Alt+Enter on a card of the script, or on a line with a voice | Shows its picture large, or plays it, and stops. The same for what a menu or the finder is at |
| Left, Right, Enter, Escape in the preview | The one before, the next one; what its button says; back to where it was opened |
| Ctrl or Shift with a press in a list | One more, or all up to it |
| Shift+F10 on something of a list | All that can be done with it |
| Escape while something is dragged | Puts it back |
| Space on the stage | On |
| Page Down, Page Up on the stage and on what is on it | On, and back |
| Enter on somebody, on the picture or on the words | Changes them, beside the script. Beside a translation the words open theirs |
| Arrows on somebody on the stage | Move them by a hundredth, with Shift by five |
| Enter, Escape in the words on the stage | Keeps them, leaves them as they were. Shift+Enter breaks the line |
| Arrows on presets, corners, beginnings | Take the next one; together they are one stop of Tab |
| Arrows, Home, End on the ruler of a movement | Move its line by 50 ms, with Shift by 10. Space plays |
| Arrows, Delete on a key of a movement | Move it by 50 ms, with Shift by 10; remove it |
| Shift+F10 on a game of the start screen | Open it, show its folder, take it off the list |
| Ctrl+Enter, Ctrl+Shift+Enter in the texts and voices of a language | Keep what is typed and go on to the next, back to the one before |
| Arrows on a part of a screen, or on a layer | Move it by a point, with Shift by ten |
| Ctrl+Z, Ctrl+Shift+Z outside of a field | Takes the last change to the script, or on a page of forms the last one there, back, and does it again |

Ctrl is Command on a Mac. Everything else is also a stop of Tab, and says its name and state to a screen reader.

## Words

Studio speaks English, Simplified Chinese and Japanese: the computer's language, or the one chosen on the start screen or
in the game's menu. The words of the player on the stage follow it; the game's own do not.

- The code has the English words, in `t("…")` where they are shown, `tn` for a number of things, and `w` in tables of the
  code that something shows with `t` later. `words/<language>.json` has the others by the English ones.
- One English word can be two elsewhere. What comes after `||` says which it is, and is never shown:
  `t("Lines||somebody says")`, `t("Play from here||the game")`.
- `src/wording.ts` puts names and phrases one after the other, with the marks each language has between them.
- What tries a game out is called playing it for a test (试玩, テストプレイ); a sound is played (播放, 再生). What leaves
  Studio is exported. A part of the story is 剧情段落 or パート, a part of a screen 部件 or 部品.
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
