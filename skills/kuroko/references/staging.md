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
| `@show rin/shy` | `outfit=uniform`, `pose=lean`, `at=`, `scale=1.1`, `flip=true`, `z=2`, `enter=name(duration)`, `wait`, and a [look](#turned-colored-blended) |
| `@move rin` | `at=`, `scale=`, `rotate=`, `opacity=`, `tint=`, `duration=600ms`, `ease=`, `wait` |
| `@hide rin`, `@hide all` | `exit=name(duration)`, `wait` |
| `@prop key "description"` | A thing on the stage: `at=`, `size=0.3` (of the stage's height), `flip=true`, `z=2`, `enter=name(duration)`, `wait`, and a look. Written again it changes, over `duration=` with `ease=` |
| `@prop key clear`, `@prop all clear` | `exit=name(duration)`, `wait` |
| `@camera` | `zoom=1.2`, `pan=(-0.05, 0)`, `roll=8` (leans to the right by so many degrees, to the left below 0), `shake=0.6(400ms)`, `duration=`, `reset`, `wait` |
| `@animate rin nod` | Moves somebody, a prop (`prop:lamp`) or the `camera` as `animations/nod.yaml` says: [Movements](#movements). `wait`. `@animate rin stop` ends one that repeats |
| `@fx name` | `on=rin` or `on=prop:lamp` for one alone, `intensity=0.6`, `duration=`, `clear`. Without a duration or with one it lasts until `clear`; `flash` is over by itself |
| `@video key` | `skippable=false`, `loop=true` (behind the characters, muted) |

- **Places** (`at=`): `far_left`, `left`, `center_left`, `center`, `center_right`, `right`, `far_right`, or `(x, y)`
  from 0 to 1, which is where their feet are. Without `at`, characters share the stage evenly and make room for each
  other. For a prop `(x, y)` is its middle, and a named place is that far across, a little above the middle.
- **Leaning**: `roll` stays until it is set again or `reset`. The camera goes as near as it has to for no corner to be empty,
  so a wide lean shows less of the picture.
- **Transitions**: `none`, `dissolve`, `fade_black`, `fade_white`, `wipe_left`, `blinds`, and `rule("clock", 0.8s)`,
  which follows a picture: see below. A game can bring more: [look.md](look.md)
- **Entrances and exits**: `none`, `fade`, `slide_left`, `slide_right`, `slide_up`, `slide_down`, `pop`. Left and
  right name the side they come from or go to.
- **Easing**: `linear`, `ease`, `ease_in`, `ease_out`, `ease_in_out`, `spring`
- **Effects**: `sepia`, `blur`, `vignette`, `flash`, `glitch`, and weather: `rain`, `snow`, `sakura` (petals), `dust`
  (motes in the light). More `intensity` is more drops, flakes, petals or motes. On one
  character or prop go all but `vignette` and weather. A game can bring more of both: [look.md](look.md)

A `rule` transition follows a mask, a grayscale picture: the new background comes first where the mask is black and last
where it is white. A round gradient opens from the middle, a gradient around a point sweeps like the hand of a clock,
stripes make blinds. The mask is an asset like any other, and may be written with its folder and ending:

```markdown
@bg platform transition=rule("masks/clock.png", 0.8s)
```

Without the file it is a dissolve of the same length.

A new `@bg` leaves characters and props where they are: when the place changes, write `@hide all` and `@prop all clear`
with it. An event picture hides both until the next `@bg`.

Whoever speaks is lit, the others dim. A dialogue line with an expression changes the sprite by itself, so `@show` is
only for coming in, moving or a silent change.

### Turned, colored, blended

`@show` and `@prop` take these, `@move` the first three, which then change over its duration. They stay until something
else is said, or until who has them leaves:

| Option | What it does |
|---|---|
| `rotate=8` | Turned by degrees, clockwise, around the feet or the middle of a prop |
| `opacity=0.5` | Half to be seen: a ghost, a memory |
| `tint=#8fa8d8` | The colors are multiplied by this one: night, firelight. `none` takes it off. White changes nothing |
| `blend=add` | How it lies over what is behind it: `add` for light, `multiply` for shadow, `screen` for smoke and glass, `normal` |

### Movements

What nods, jumps, trembles or sways has a file in `animations/`, and its name is what `@animate` calls it:

```yaml
# animations/nod.yaml
duration: 0.6s
tracks:
  y:                                  # down, in heights of the stage
    - { at: 0.2s, value: 0.03 }
    - { at: 0.6s, value: 0 }
  rotate:
    - { at: 0.3s, value: 4, ease: ease_out }
    - { at: 0.6s, value: 0 }
```

- **Tracks**: `x` and `y` (added to the place, in widths and heights of the stage), `scale` (a factor), `rotate` (added,
  in degrees), `opacity` (a factor), `tint` (a color over it). The camera has the first
  four.
- A track starts with what changes nothing unless it has a key at `0s`, and stays as its last key has it. So a movement
  that ends elsewhere has moved who it was for: end with `value: 0` for one that comes back.
- `ease` of a key is the pace up to it, and `ease` of the file goes for keys that have none: any but `spring`.
  `ease_in_out` without either.
- `loop: true` repeats until `@animate … stop`, until another repeats in its place, or until who it is on leaves. It is
  laid over where they stand, so `@move` and movements that play once go on beside it. Let the last key be as the first.
- A click that skips the staging shows the end at once. With less motion on, a movement is at its end at once and what
  repeats stands still: nothing the story needs may be told by it alone.
- Studio draws the same file as a timeline, below the stage.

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
| `@bgm key` | `next=key` (this one once, then that one around and around), `fade=1s`, `volume=0.8`, `pan=`, `lowpass=`, `loop_start=12.5`, `loop_end=73.2` (seconds). The same key again plays on |
| `@bgs id key` | Ambience; several at once, each with an id. `fade=`, `volume=`, `pan=`, `lowpass=` |
| `@se key` | `volume=`, `rate=`, `pan=`, `lowpass=`, and `loop` with `fade=` for one that goes on until `@stop se:key` |
| `@voice key` | `char=rin`; usually written on the line instead, or found by itself: see below |
| `@stop bgm`, `@stop bgs`, `@stop bgs:id`, `@stop se`, `@stop se:key`, `@stop voice`, `@stop all` | `fade=` |

`pan` goes from -1, left, to 1, right. `lowpass=800` takes away what is above so many hertz: music from the next room, a
voice on the telephone line. The same key written again with another `volume`, `pan` or `lowpass` glides there, over its
`fade`. What repeats and what is still to come are part of a save.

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

Then `@heartbeat strength=0.8` is a directive as any other, on a line, and in `{do: …}` or as an action of an option where
all its parts may stand there. A parameter with nothing after the colon has to be given. It stands for the directives that
every game has, not for others of the game's own; there is no code in it. `kuroko check` reports a mistake where it is
defined and where it is used.

How Studio asks for the parameters can be said beside them. What the directive stands for stays the same:

```yaml
heartbeat:
  params: { strength: 0.4, sound: heart }
  fields:
    strength: { label: How hard, control: slider, min: 0, max: 1, step: 0.05 }
    sound: { label: What is heard, control: audio, kind: se }
  do:
    - "@camera shake={strength}(300ms)"
    - "@se {sound}"
```

The hints are those of `editor` in [custom-ui.md](custom-ui.md#in-a-file-of-its-own); `image` and `audio` need a `kind`.

## Files

A key is a file name without its ending.

| What | Where | Endings |
|---|---|---|
| `@bg rooftop` | `assets/bg/rooftop.png` | png, webp, jpg, jpeg |
| `@cg kiss` | `assets/cg/kiss.png` | the same |
| `rule("clock")` | `assets/masks/clock.png`, grayscale, 16:9 like the stage | the same |
| `rin/shy` | what the card says, else `assets/chars/rin_shy.png` | the same |
| Rin as a model | `assets/models/rin.inp`, named in the card: [models.md](models.md) | inp, inx, model3.json, skel, json |
| `@prop lantern` | `assets/props/lantern.png`, cut out, on nothing | the same, or yaml: see [Pictures that move](#pictures-that-move) |
| `@animate rin nod` | `animations/nod.yaml` | yaml |
| `@bgm`, `@bgs`, `@se`, voices | `assets/audio/bgm/`, `bgs/`, `se/`, `voice/` | ogg, mp3, wav, flac |
| `@video opening` | `assets/video/opening.mp4` | mp4, webm, mov |
| The title screen | `assets/bg/title.*` and `assets/audio/bgm/title.*` | |

The stage is 1920 × 1080 unless `kuroko.json` says otherwise ([project.md](project.md)). Draw characters 972 points tall
(nine tenths of the stage) with their feet or their cut at the lower edge; `default_scale` in the card corrects the rest.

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

- `id` is the name of the file. `theme_color` is `#rrggbb`. `profile` is for whoever writes, and players never see it.
- They come on as `normal`, or as the first expression by name where there is none.
- `facing` says which way the pictures look, `left` or `right`, for whoever stages them; `flip=true` turns one around.
- `voice_gain: 1.4` makes somebody's recordings louder, from 0 to 4. `default_scale` is 0.01 to 10.
- `anchor: [0.5, 1.0]` is the point of the picture that stands at their place, from its top left corner: the middle of
  the lower edge without it.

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

### Pictures that lie over each other

Where only the face and the clothes change, the card has `layers`, from the bottom up, and the expressions need nothing
after their name:

```yaml
expressions:
  normal:
  smile:
  laugh:
layers:
  - assets/chars/haru/body.png
  - image: assets/chars/haru/outfit/{outfit}.png
    offset: [12, 210]
  - image: assets/chars/haru/face/{expression}.png
    offset: [40, 71]
  - image: assets/chars/haru/tie.png
    offset: [58, 220]
    when: { outfit: uniform, expression: [smile, laugh] }
```

- The lowest layer is the size of the whole. `offset` is where the left and the top of another one are on it, in its
  pixels; without one it lies over all of it.
- `{expression}`, `{outfit}` and `{pose}` stand for a picture for each. `when` has a layer only with some of them, one or
  a list.
- An expression that has a picture or `layers` of its own keeps those.

A PSD file becomes such a card with `kuroko psd haru.psd <dir>`, or `character_from_psd`. Folders in it say what is in
them: every layer in `faces` is an expression, in `outfits` something to wear, in `poses` a way to stand, and `mouth` and
`blink` have what moves (also in Japanese and Chinese, such as `表情` or `服装`). What else is shown is always there. The
card remembers the file under `psd`, with `names` for layers that the game calls something else: run it again when the
drawing changed, and those stay. Masks and blend modes are drawn into the pictures. Read what it `left_out`:
hidden layers, effects and adjustments that only the program it was drawn in knows, and a layer that blends with one that
is another picture in the game. Merge those there.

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

## Pictures that move

Everything here is for games that have the pictures. A card without it looks as before. For somebody who moves as a whole,
see [models.md](models.md).

```yaml
expressions:
  wave: { frames: ["assets/chars/rin/wave_1.png", "assets/chars/rin/wave_2.png"], rate: 8 }
  gasp: { frames: ["assets/chars/rin/gasp_1.png", "assets/chars/rin/gasp_2.png"], rate: 12, once: true }
mouth: ["assets/chars/rin/{expression}_half.png", "assets/chars/rin/{expression}_open.png"]
blink: ["assets/chars/rin/{expression}_half_shut.png", "assets/chars/rin/{expression}_shut.png"]
```

- **`mouth`** lies over the picture while they speak: hardly open first, wide open last, one to four pictures as large as
  the sprite with nothing but the mouth on them. It follows how loud the voice is at that moment, and shuts when the voice
  ends or is cut off. Without a voice it moves while the line is written.
- **`blink`** is the same for the eyes, half shut first and shut last. They blink every few seconds, each in their own time.
- `{expression}`, `{outfit}` and `{pose}` stand for what they show now. An expression without such a file stays still, and
  `kuroko check` names the ones that are missing.
- **`frames`** follow one another, `rate` of them in a second (12 without it), around and around, or `once` and the last
  one stays. A prop has them in `assets/props/lantern.yaml` in place of a picture: `frames: [lantern_1.png, lantern_2.png]`.
  An animated WebP or PNG in place of a picture moves by itself.
- Pictures taken of the stage (`kuroko render`, saves), skipping and less motion show the first frame, or the last one of
  `once`, eyes open and mouth shut. Each frame takes as much memory as a picture: keep them few, and no larger than needed.

## Working without art

Nothing breaks without a file. A background shows its description, a character shows a figure in their color with the
expression's `placeholder`, a prop a card with its description, a sound stays silent, and `kuroko check --json` lists all of them in `unresolved_assets`:
that list is the work order for artists. Describe place, light and mood in a background; pose and face in an expression.
To deliver a file, save it under the path the diagnostic names. No script changes.
