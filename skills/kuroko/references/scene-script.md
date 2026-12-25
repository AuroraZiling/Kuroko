# The scene script

```markdown
---
id: ch01_rooftop
title: The Rooftop
default_mode: adv
---

## start | After School

@bg rooftop "School rooftop at sunset, wire fence, long shadows" transition=dissolve(0.8s)
@bgm evening fade=1s
@show rin/normal at=center enter=fade

**Rin** (shy): You came. {w=0.4}I didn't think you would.

The wind turns a page of the notebook between you.

@choice
- Sit down beside her -> @set affection.rin += 1; @jump #stay
- Ask about the letter [if: has_letter] -> @jump ch02_letter#start
- Say what you came to say [disabled_if: affection.rin < 3, hint: "Not brave enough yet"] -> @jump #confess
```

A **beat** is what the player stops for: one line, one menu, one call. A blank line ends it.

What is between the `---` can be left out. `id` is the name of the file without it, `title` is what the player's saves
say, `default_mode` is how the scene begins ([Pace and presentation](#pace-and-presentation)), and `chapter` is a note for
you.

## Structure

| Write | For |
|---|---|
| `## id` or `## id \| Shown title` | A label, a node of the story graph. Text before the first one belongs to `start` |
| `@jump #label`, `@jump scene#label` | Going there |
| `@call #label`, `@call scene#label` | Playing that part and coming back: see below |
| `@return`, the end of a scene | Back to the call. Where nothing was called, the story stops without an ending |
| `@ending id "Title"` | An ending, kept in the gallery |
| `<!-- note -->` | A comment; it also ends a paragraph |

A label that ends without a jump goes on into the next one.

### Parts that are played from several places

```markdown
@call #weather(who="Rin") -> weather
@jump #hall

## weather

@local roll = 0
@random local.roll = 1..6
**Rin**: Look at that sky, {{local.who}} says.
@if local.roll > 4
@return "rain"
@endif
@return "sun"
```

- `@call` plays the label and goes on after itself, wherever it is written: also as the action of an option. Lead the
  story past the part, as the `@jump` does here, or it runs into it once more. `(name=value)`
  hands values over, `-> variable` takes what `@return <value>` gives back.
- Values of a call are `local.<name>`: those handed over, and those that `@local name = value` makes. They are there
  until the call is over, need no declaration, and no other call sees them. `@set local.name += 1` changes one.
- Such a part can call another. A `@jump` inside stays in the call; `@ending` ends the story from anywhere.
- `kuroko check` finds a call that never comes back, a `local.` value that is not set on every way, and a result of the
  wrong type. More than 100 calls inside each other stop the story (`KRK-E005`).

## Lines

| Write | For |
|---|---|
| `**Rin**: Text` | Dialogue. A character's id, name or alias |
| `**Rin** (shy): Text` | The same with an expression |
| `**Rin** (shy, voice=rin_012): Text` | And a voice file |
| `**Rin** as "???": Text` | Another name on the plate |
| `Text` | Narration |

A paragraph may go over several lines; its line breaks are kept.

| Inside a line | |
|---|---|
| `{w}`, `{w=0.5}` | Wait for a click; wait half a second |
| `{nw}` | Go on by itself once the line is written |
| `{speed=0.5}…{/speed}`, `{size=1.2}…{/size}` | Slower; larger |
| `{shake}…{/shake}`, `{wave}…{/wave}` | Moving letters |
| `{color=#f472b6}…{/color}` | A color |
| `{b}…{/b}`, `{i}…{/i}` | Bold; slanted |
| `{font=letter}…{/font}` | A font that the theme names, for a letter or a sign ([look.md](look.md)) |
| `{ruby:base\|reading}` | An annotation over a word |
| `{term:mill\|the old mill}` | Words that players can press to read `glossary/mill.md` |
| `{do: @se slap; @show rin/shocked}` | Staging at this very character: pictures, sound and `@hud`, not `@video`, `@wait`, `@mode` or logic |
| `{{player.name}}` | A variable's value; in the names of [staging](staging.md) as well |
| `\{ \* \@ \# \< \- \[ \\` | The character itself |

## Menus

`- Label [if: expr] [disabled_if: expr, hint: "why"] -> action; action`. Actions are `@jump`, `@call`, `@return`, `@set`,
`@local` and `@random`: what an option stages stands in the label it leads to. The arrow is required, and without a
`@jump` the story goes on after the menu. An option whose `if` is false is hidden; one whose `disabled_if` is true shows
its hint. A menu without any open option is passed over. The line before the menu stays on screen as its question.

`@choice timeout=5s default=2` gives the player five seconds, then takes the second option. Options are counted from 1 as
they are written, hidden ones too; for one that is hidden or closed, the first open one is taken. Players can ask for
more time in the settings, or for no limit at all, and the clock stands still while a menu is open: never make a story
depend on being quick.

## State

```markdown
@set affection.rin += 1
@set persistent.clears += 1
@if affection.rin >= 3 && !has_letter
…
@elif contains(items, "key")
…
@else
…
@endif
```

Types are `bool`, `int`, `float`, `string` and `list`. Operators: `+ - * / %`, `== != < <= > >=`, `&& || !`, and
`contains(list, value)`, `len(x)`, `min`, `max`, `clamp`. `=`, `+=`, `-=` and `*=` assign; lists take `+=` and `-=`.
Dividing two `int` gives an `int`. Each variable is declared in `kuroko.json` first: [project.md](project.md).

Variables go back when the player does. `persistent.` ones never do: they last across playthroughs, for a second route
or a changed line. One that grows out of its own value, as `clears` does above, still counts once in a playthrough,
however often the player goes back and reads on. Loading a save plays on from there and can count again.

## Chance

`@random mood = 1..3` puts a whole number from 1 to 3, both included, into an `int` variable; the ends may be expressions.
It is rolled once: going back or loading gives the same number again, so nobody can try for a better one. A
sweep tries every number that the story goes by, and `playtest --route … --rolls 3` replays one.

## The glossary

`glossary/<key>.md` explains a word of the story. Its first heading, or `title` in its frontmatter, is what it is called;
below it are paragraphs, with the tags of a line. `{term:<key>|<words>}` leads to it, from any line or option. The
player's menu lists the entries whose words were read. Mark a word where it is new, not every time.

```markdown
# The old mill

It has stood still since the flood. {i}Nobody says why.{/i}
```

## Pace and presentation

| Write | For |
|---|---|
| `@mode nvl`, `@mode adv`, `@mode nvl_clear` | Full-screen pages; the box again; a fresh page |
| `@mode bubble` | Speech bubbles beside who speaks. What is told, and who is not on the stage, stands at its foot |
| `@mode chat as=haru` | Messages on a phone. `as` says whose phone it is: their messages are at the other side |
| `@wait 0.8s`, `@wait 2s lock` | A pause; one that a click does not cut short |
| `@hud hide`, `@hud show` | The values in the corner |
| `@call ui:Name(key=value) -> variable` | A screen of the game's own ([custom-ui.md](custom-ui.md)) |

Durations have a unit: `300ms`, `0.8s`. `default_mode` in the frontmatter says how a scene begins: `adv`, `nvl`, `bubble`
or `chat`. Keep the lines of a bubble short: `check` warns earlier there. Where a bubble points on somebody is
`bubble_anchor` on their card ([staging.md](staging.md)).
