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

## Structure

| Write | For |
|---|---|
| `## id` or `## id \| Shown title` | A label, a node of the story graph. Text before the first one belongs to `start` |
| `@jump #label`, `@jump scene#label` | Going there |
| `@return`, the end of a scene | The story stops without an ending |
| `@ending id "Title"` | An ending, kept in the gallery |
| `<!-- note -->` | A comment; it also ends a paragraph |

A label that ends without a jump goes on into the next one.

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
| `{ruby:base\|reading}` | An annotation over a word |
| `{do: @se slap; @show rin/shocked}` | Staging at this very character |
| `{{player.name}}` | A variable's value; in the names of [staging](staging.md) as well |
| `\{ \* \@ \# \< \- \[ \\` | The character itself |

## Menus

`- Label [if: expr] [disabled_if: expr, hint: "why"] -> action; action`. Actions are `@set`, `@jump` and `@call`. The
arrow is required. An option whose `if` is false is hidden; one whose `disabled_if` is true shows its hint. A menu
without any open option is passed over. The line before the menu stays on screen as its question.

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
Dividing two `int` gives an `int`.

Variables go back when the player does. `persistent.` ones never do: they last across playthroughs, for a second route
or a changed line. One that grows out of its own value, as `clears` does above, still counts once in a playthrough,
however often the player goes back and reads on. Loading a save plays on from there and can count again.

## Pace and presentation

| Write | For |
|---|---|
| `@mode nvl`, `@mode adv`, `@mode nvl_clear` | Full-screen pages; the box again; a fresh page |
| `@wait 0.8s`, `@wait 2s lock` | A pause; one that a click does not cut short |
| `@hud hide`, `@hud show` | The values in the corner |
| `@call ui:Name(key=value) -> variable` | A screen of the game's own ([custom-ui.md](custom-ui.md)) |

Durations have a unit: `300ms`, `0.8s`.
