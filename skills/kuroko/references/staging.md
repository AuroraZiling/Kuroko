# Staging

Staging directives run together, at once, up to the next beat. Add `wait` to one and the rest wait for it:

```markdown
@bg platform "Country platform at night, one lit carriage" transition=fade_black(1.2s) wait
@show rin/normal at=left enter=slide_left(0.4s)
```

## Pictures

| Directive | Options |
|---|---|
| `@bg key "description"` | `transition=name(duration)`, `wait` |
| `@cg key "description"` | The same, and `unlock=false` to keep it out of the gallery. Hides the characters until the next `@bg` |
| `@show rin/shy` | `outfit=uniform`, `pose=lean`, `at=`, `scale=1.1`, `flip=true`, `z=2`, `enter=name(duration)`, `wait` |
| `@move rin` | `at=`, `scale=`, `duration=600ms`, `ease=`, `wait` |
| `@hide rin`, `@hide all` | `exit=name(duration)`, `wait` |
| `@prop key "description"` | A thing on the stage: `at=`, `size=0.3` (of the stage's height), `flip=true`, `z=2`, `enter=name(duration)`, `wait`. Written again it changes, over `duration=` with `ease=` |
| `@prop key clear`, `@prop all clear` | `exit=name(duration)`, `wait` |
| `@camera` | `zoom=1.2`, `pan=(-0.05, 0)`, `shake=0.6(400ms)`, `duration=`, `reset`, `wait` |
| `@fx name` | `intensity=0.6`, `duration=`, `clear`. Without a duration or with one it lasts until `clear`; `flash` is over by itself |
| `@video key` | `skippable=false`, `loop=true` (behind the characters, muted) |

- **Places** (`at=`): `far_left`, `left`, `center_left`, `center`, `center_right`, `right`, `far_right`, or `(x, y)`
  from 0 to 1, which is where their feet are. Without `at`, characters share the stage evenly and make room for each
  other. For a prop `(x, y)` is its middle, and a named place is that far across, a little above the middle.
- **Transitions**: `none`, `dissolve`, `fade_black`, `fade_white`, `wipe_left`, `blinds`, and `rule("clock", 0.8s)`,
  which follows a picture: see below
- **Entrances and exits**: `none`, `fade`, `slide_left`, `slide_right`, `slide_up`, `slide_down`, `pop`. Left and
  right name the side they come from or go to.
- **Easing**: `linear`, `ease`, `ease_in`, `ease_out`, `ease_in_out`, `spring`
- **Effects**: `sepia`, `blur`, `vignette`, `flash`, `glitch`, and weather: `rain`, `snow`, `sakura` (petals), `dust`
  (motes in the light). More `intensity` is more drops, flakes, petals or motes. A game can bring more:
  [look.md](look.md)

A `rule` transition follows a mask, a grayscale picture: the new background comes first where the mask is black and last
where it is white. A round gradient opens from the middle, a gradient around a point sweeps like the hand of a clock,
stripes make blinds. The mask is an asset like any other, and may be written with its folder and ending:

```markdown
@bg platform transition=rule("masks/clock.png", 0.8s)
```

Without the file, and in a web export, it is a dissolve of the same length. Weather in a web export is simpler.

A new `@bg` leaves characters and props where they are: when the place changes, write `@hide all` and `@prop all clear`
with it. An event picture hides both until the next `@bg`.

Whoever speaks is lit, the others dim. A dialogue line with an expression changes the sprite by itself, so `@show` is
only for coming in, moving or a silent change.

## Names from variables

A name can have variables in it, so that what was chosen shows without an `@if` for each case:

```markdown
@bg hill_{{time}}
@show rin/{{mood}} outfit={{outfit}}
@prop {{present}} at=(0.6, 0.55) size=0.2
@bgm {{time}}_theme
```

It goes for the keys of pictures, props, masks, videos, music, sounds and voices, and for expressions, outfits and poses;
not for characters, labels, effects or numbers. Use `string` or `int` variables with plain names in them. `kuroko check`
finds a variable that does not exist and a name nothing can fit; a value without a file shows a placeholder.

## Sound

| Directive | Options |
|---|---|
| `@bgm key` | `fade=1s`, `volume=0.8`, `loop_start=12.5`, `loop_end=73.2` (seconds). The same key again plays on |
| `@bgs id key` | Ambience; several at once, each with an id. `fade=`, `volume=` |
| `@se key` | `volume=`, `rate=` |
| `@voice key` | `char=rin`; usually written on the line instead, or found by itself: see below |
| `@stop bgm`, `@stop bgs`, `@stop bgs:id`, `@stop voice`, `@stop all` | `fade=` |

### Voices by the names of lines

With `"audio": { "auto_voice": true }` in `kuroko.json` a line needs no voice in the script. It plays
`assets/audio/voice/<scene>/<id>.ogg`, by the id that `kuroko freeze-ids` gave it, where that file exists; in a
translation first `voice/<language>/<scene>/<id>`. A voice that is written, in the script or the translation, comes
before it. Write `voiced: true` on the card of everybody who has a voice: `kuroko check` then lists each of their lines
that is still to be recorded, with its words, and files that no line finds.

## Directives of the game's own

What is staged the same way again and again gets a name in `directives.yaml`:

```yaml
heartbeat:
  description: The picture beats once
  params: { strength: 0.4, sound: heart }
  do:
    - "@camera shake={strength}(300ms)"
    - "@se {sound}"
```

Then `@heartbeat strength=0.8` is a directive as any other, on a line, in `{do: …}` and as an action of an option as far
as its parts may stand there. A parameter with nothing after the colon has to be given. It stands for the directives that
every game has, not for others of the game's own; there is no code in it. `kuroko check` reports a mistake where it is
defined and where it is used.

## Files

A key is a file name without its ending.

| What | Where | Endings |
|---|---|---|
| `@bg rooftop` | `assets/bg/rooftop.png` | png, webp, jpg, jpeg |
| `@cg kiss` | `assets/cg/kiss.png` | the same |
| `rule("clock")` | `assets/masks/clock.png`, grayscale, 16:9 like the stage | the same |
| `rin/shy` | what the card says, else `assets/chars/rin_shy.png` | the same |
| `@prop lantern` | `assets/props/lantern.png`, cut out, on nothing | the same |
| `@bgm`, `@bgs`, `@se`, voices | `assets/audio/bgm/`, `bgs/`, `se/`, `voice/` | ogg, mp3, wav, flac |
| `@video opening` | `assets/video/opening.mp4` | mp4, webm |
| The title screen | `assets/bg/title.*` and `assets/audio/bgm/title.*` | |

The stage is 1920 × 1080. Draw characters 972 points tall (nine tenths of the stage) with their feet or their cut at the
lower edge; `default_scale` in the card corrects the rest.

## Character cards

```yaml
id: rin
name: Rin
aliases: ["Rin-chan"]
theme_color: "#f472b6"   # the nameplate
facing: right
default_scale: 1.0
profile: |
  Says what she thinks at once, except when it matters.
expressions:
  normal: "assets/chars/rin_normal.png"
  shy:
    placeholder: "Turned half away, tucking her hair behind her ear"
  angry:
    layers: ["assets/chars/rin/body.png", "assets/chars/rin/face_angry.png"]
```

### Outfits and poses

Somebody who changes clothes has a list of `outfits`, and of `poses` where they stand in more than one way. In the path
of a picture `{outfit}` and `{pose}` stand for the current ones:

```yaml
id: haru
name: Haru
theme_color: "#38bdf8"
outfits: [casual, uniform]
poses: [stand, lean]
expressions:
  normal: "assets/chars/haru/{outfit}/{pose}/normal.png"
  laugh:
    layers: ["assets/chars/haru/{outfit}/{pose}/body.png", "assets/chars/haru/{pose}/laugh.png"]
```

The first of each is how they come on. `@show haru outfit=uniform` changes it, and it stays, also while they are away,
until another `@show` says otherwise. Each expression has a picture for every outfit and pose; `kuroko check` lists those
that are still to be drawn. Use expressions for the face, outfits and poses for the rest: not `school_shy` and `casual_shy`.

### The face beside the words

`face` shows whoever speaks in the dialogue box as well, with the expression and the clothes of the line, also when they
are not on the stage. It is a square of the sprite, with the middle of the face and the height of the square as parts of
the picture, or pictures of its own:

```yaml
face: { x: 0.5, y: 0.14, size: 0.22 }
```

```yaml
face: "assets/chars/haru/{outfit}/face_{expression}.png"
```

Where it stands and how large it is, is said in the theme ([look.md](look.md)). Somebody without a `face` has none.

In `@mode bubble` a bubble points at the mouth: a little under the middle of a face that is cut out, else where the head
of somebody who stands usually is. `bubble_anchor: [0.48, 0.2]` on the card names another place on the picture, from its
top left corner (0 to 1).

## Working without art

Nothing breaks without a file. A background shows its description, a character shows a figure in their color with the
expression's `placeholder`, a prop a card with its description, a sound stays silent, and `kuroko check --json` lists all of them in `unresolved_assets`:
that list is the work order for artists. Describe place, light and mood in a background; pose and face in an expression.
To deliver a file, save it under the path the diagnostic names. No script changes.
