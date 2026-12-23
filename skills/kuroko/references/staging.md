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
| `@show rin/shy` | `at=`, `scale=1.1`, `flip=true`, `z=2`, `enter=name(duration)`, `wait` |
| `@move rin` | `at=`, `scale=`, `duration=600ms`, `ease=`, `wait` |
| `@hide rin`, `@hide all` | `exit=name(duration)`, `wait` |
| `@camera` | `zoom=1.2`, `pan=(-0.05, 0)`, `shake=0.6(400ms)`, `duration=`, `reset`, `wait` |
| `@fx name` | `intensity=0.6`, `duration=`, `clear`. Without a duration or with one it lasts until `clear`; `flash` is over by itself |
| `@video key` | `skippable=false`, `loop=true` (behind the characters, muted) |

- **Places** (`at=`): `far_left`, `left`, `center_left`, `center`, `center_right`, `right`, `far_right`, or `(x, y)`
  from 0 to 1. Without `at`, characters share the stage evenly and make room for each other.
- **Transitions**: `none`, `dissolve`, `fade_black`, `fade_white`, `wipe_left`, `blinds`, and `rule("clock", 0.8s)`,
  which follows a picture: see below
- **Entrances and exits**: `none`, `fade`, `slide_left`, `slide_right`, `slide_up`, `slide_down`, `pop`. Left and
  right name the side they come from or go to.
- **Easing**: `linear`, `ease`, `ease_in`, `ease_out`, `ease_in_out`, `spring`
- **Effects**: `sepia`, `blur`, `vignette`, `flash`, `glitch`, and weather: `rain`, `snow`, `sakura` (petals), `dust`
  (motes in the light). More `intensity` is more drops, flakes, petals or motes

A `rule` transition follows a mask, a grayscale picture: the new background comes first where the mask is black and last
where it is white. A round gradient opens from the middle, a gradient around a point sweeps like the hand of a clock,
stripes make blinds. The mask is an asset like any other, and may be written with its folder and ending:

```markdown
@bg platform transition=rule("masks/clock.png", 0.8s)
```

Without the file, and in a web export, it is a dissolve of the same length. Weather in a web export is simpler.

Whoever speaks is lit, the others dim. A dialogue line with an expression changes the sprite by itself, so `@show` is
only for coming in, moving or a silent change.

## Sound

| Directive | Options |
|---|---|
| `@bgm key` | `fade=1s`, `volume=0.8`, `loop_start=12.5`, `loop_end=73.2` (seconds). The same key again plays on |
| `@bgs id key` | Ambience; several at once, each with an id. `fade=`, `volume=` |
| `@se key` | `volume=`, `rate=` |
| `@voice key` | `char=rin`; usually written on the line instead |
| `@stop bgm`, `@stop bgs`, `@stop bgs:id`, `@stop voice`, `@stop all` | `fade=` |

## Files

A key is a file name without its ending.

| What | Where | Endings |
|---|---|---|
| `@bg rooftop` | `assets/bg/rooftop.png` | png, webp, jpg, jpeg |
| `@cg kiss` | `assets/cg/kiss.png` | the same |
| `rule("clock")` | `assets/masks/clock.png`, grayscale, 16:9 like the stage | the same |
| `rin/shy` | what the card says, else `assets/chars/rin_shy.png` | the same |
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
  school_shy:
    layers: ["assets/chars/rin/body.png", "assets/chars/rin/face_shy.png"]
```

## Working without art

Nothing breaks without a file. A background shows its description, a character shows a figure in their color with the
expression's `placeholder`, a sound stays silent, and `kuroko check --json` lists all of them in `unresolved_assets`:
that list is the work order for artists. Describe place, light and mood in a background; pose and face in an expression.
To deliver a file, save it under the path the diagnostic names. No script changes.
