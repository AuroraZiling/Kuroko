# The look of a game

`theme.json` dresses the whole player without code. Everything in it is optional:

```json
{
  "preset": "paper-novel",
  "tokens": { "accent": "#9a3412", "dialogue_bg": "rgba(250, 244, 230, 0.95)", "dialogue_text": "#292524",
              "nameplate_bg": "#9a3412", "radius_px": 6, "backdrop_blur_px": 0 },
  "typography": { "font_family": "assets/fonts/Lora.ttf", "title_font_family": "assets/fonts/Playfair.ttf",
                  "dialogue_font_size": 22, "line_height": 1.6, "reader_fonts": ["sans", "assets/fonts/Lexend.ttf"],
                  "fonts": { "letter": "assets/fonts/Caveat.ttf" } },
  "menu": { "background": "#2b1d14", "card": "#382b22" },
  "dialogue": { "position": "bottom", "width_px": 1160, "lines": 3, "face": { "side": "left", "size_px": 132 } },
  "boxes": { "dialogue": { "image": "paper", "slice_px": 48, "edge_px": 24 }, "choice": { "image": "ribbon", "slice_px": 32 } },
  "layout": { "title": { "anchor": "top", "offset": [0, 72], "width": 900 }, "menu": { "anchor": "right" } },
  "hud": { "enabled": true, "position": "top-right", "items": [{ "label": "Rin", "expr": "affection.rin" }] },
  "sounds": { "press": "ui/press", "open": "ui/page" }
}
```

| Part | Says |
|---|---|
| `preset` | What the rest starts from: `glass-light` (without it), `noir-suspense`, `paper-novel`, `cyber-neon` |
| `tokens` | The accent of buttons, and the dialogue: its box, its text, the nameplate of somebody without a color, corners, the blur behind. `read_text` is the color of lines the player read before and of options they chose before; without it nothing is marked. `title_text` colors the game's name on the title screen, `choice_bg` and `choice_text` the options of a menu |
| `typography` | `sans`, `serif`, `mono`, a family the player's computer has, or a font file. `title_font_family` is for the game's title and headings, `reader_fonts` are others the player may read in instead. `fonts` names those that `{font=letter}` sets single words in; a player who chose a font of their own reads all in that one. `dialogue_font_size` is 8 to 96, `line_height` 0.8 to 4, and `title_font_size` (12 to 200) is for the name on the title screen. `shadow`, `glow` and `outline` are below |
| `menu` | The pages for saves, settings and gallery: `background`, `foreground`, `card`, `muted`, `muted_foreground`, `border`. What is left out follows from `background`. `picture` lies behind these pages |
| `dialogue` | `position` is `bottom`, `center` or `top`; `width_px` (240 to 2400) is the most it takes of a window 1280 wide; `lines` (1 to 12) is the room it always has; `face` is where the face of who speaks stands, `left` or `right`, and how large (32 to 480), for characters whose card has one ([staging.md](staging.md)) |
| `boxes` | Pictures in place of the drawn boxes: `dialogue`, `nameplate`, `choice`, `button` (what the title screen offers). `logo` is a picture in place of the game's name there |
| `layout` | Where the parts of the screens are: below |
| `hud` | Values in a corner: `top-left`, `top-right`, `bottom-left`, `bottom-right`. `expr` is an expression like those of `@if` |
| `sounds` | Sounds of the interface, by the keys of `@se`: `move` (to a control), `press`, `open` and `close` (the menu or a question). Without them it is silent. Take short, soft ones, and leave `move` out if in doubt |

Colors are `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()` or `rgba()`. Look at the text on its box, before a bright picture and a
dark one, whenever you change either. Players set the text's size, how much the box covers, and the volume of these sounds
themselves. Where they let the box go, the words get an outline of their own.

## Where things are

`layout` moves the parts of the player's screens. One that is left out is where the player has it by itself.

```json
"layout": {
  "title": { "anchor": "bottom-right", "offset": [80, 300], "width": 560 },
  "title_menu": { "anchor": "bottom-right", "offset": [80, 72], "width": 280 },
  "dialogue": { "anchor": "left", "offset": [48, 40], "width": 560 },
  "nameplate": { "anchor": "top-left", "offset": [20, 0] },
  "choices": { "anchor": "right", "offset": [72, 0], "width": 460 },
  "menu": { "anchor": "right", "width": 260 }
}
```

- `anchor` is what a part keeps to: `top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`, `bottom` or
  `bottom-right`. `offset` is how far it is from the edges there, or to the right of and below the middle. `width` is 80
  to 2400. All in points of a window of 1280 × 720.
- `nameplate` sits on the upper edge of the dialogue box: only the three at the top, and no `width`. `menu`, the list
  beside saves and settings, is at the `left`, the `right` or the `top`, and has no `offset`.
- It is made for a wide window. In an upright one the distances shrink, the dialogue box is at the foot, and what would
  lie over another part goes under it.
- Look at the title screen, a line and a menu after changing it. In Studio, Look > Arrangement has the parts to drag.

## Words without a box

For words right on the picture, make the box clear and give the letters an edge:

```json
{
  "tokens": { "dialogue_bg": "rgba(0, 0, 0, 0)", "dialogue_text": "#ffffff", "backdrop_blur_px": 0 },
  "typography": { "outline": { "color": "#1c1917", "width": 2 }, "shadow": { "color": "rgba(0, 0, 0, 0.6)", "y": 2, "blur": 6 } }
}
```

- `outline`: a line around each letter, `width` 0.5 to 6 points; 1.5 without it. The surest on every picture.
- `shadow`: `x`, `y` and `blur` in points. `glow`: the same all around, `color` and `blur`. Take one of the two.
- They are for the dialogue. Choices, the HUD and the quick actions get a ground that their words can be read on, and the
  menus have the colors of `menu`.

## Fonts

Put `ttf`, `otf`, `woff` or `woff2` files in `assets/fonts/` and name one in `typography`. Only a file goes with the game: a family that
is merely installed on your computer is another one on the player's. Take a font with all the letters of every language
the game is told in, and one whose license lets a game carry it.

## Pictures for boxes

A box picture is in `assets/ui/` and stretches with its box. `slice_px` is how much of each of its edges is not
stretched, in pixels of the picture: as wide as its corners. `edge_px` is how wide that edge is shown, so that a picture
drawn at twice the size stays sharp. Draw the middle plain. The text keeps the color of the theme: `dialogue_text` for
dialogue and choices, and on a nameplate the color that can be read on `nameplate_bg`, so set that to the picture's own.

A layout that is different in more than this is a part of the game's own: [custom-ui.md](custom-ui.md).

## The gallery

Every `@cg` and every `@ending` gets into the gallery by itself, and so does all music that was heard. `kuroko.json` can
say more:

```json
{
  "gallery": { "groups": [{ "title": "The harbor", "cgs": ["harbor_1", "harbor_2", "harbor_3"] }] },
  "music": { "calm_sea": { "title": "Calm sea", "composer": "Ren", "order": 1 }, "sting": { "hidden": true } }
}
```

- A group is one place in the gallery, for the variants of a picture. Those that were not seen stay hidden, and are
  counted: "2 of 3". A picture in no group stands alone. The title is shown once one of its pictures was seen.
- `music` is by the keys of `@bgm`: a title in place of the key, who made it, its place in the list. `hidden` keeps out
  what is no piece of music. The music of the title screen is `title`.
- `kuroko check` reports a key that no script uses. Titles are texts of the game: `i18n extract` finds them.
- In Studio, Look > Reading again has the groups and the music, beside the map and the scenes to play again.

### Scenes to play again

```json
"replays": [
  { "title": "The confession", "scene": "ch04_roof", "first": "confess", "last": "answer", "variables": { "met": true } }
]
```

- A page of the gallery lists them. One opens once it was read to the end of `last` (by default `first` itself), and
  plays from `first` to there. It cannot be saved in, and changes nothing that the game remembers.
- It starts with the values of a new game: `variables` are those that have to be others for the scene to make sense.
- `check` finds a label that does not exist, and `playtest` plays each of them.

## The map of the story

`"flowchart": "visited"` in `kuroko.json` gives the menu a map of the labels that were read, the ways between them, the
endings, and how much is left. From a label players can read on again, with the variables of their latest visit.
`"full"` also shows the parts not read yet, without their names. The default is `"off"`.

- Labels need titles that spoil nothing: `## roof | On the roof`.
- `"flowchart": { "show": "visited", "hidden": ["ch04_roof#check"] }` leaves out labels that are only there for the
  script. The ways through them are drawn as if they were not there.

## Effects of the game's own

`@fx` knows, besides its own, every shader in `assets/effects/`: `ripple.wgsl` is `@fx ripple intensity=0.8`.

```wgsl
// Rings in water, from the middle of the stage.
fn shade(uv: vec2f) -> vec4f {
  let away = distance(uv, vec2f(0.5));
  let wave = sin(away * 60.0 - nsh.time * 6.0) * 0.03 * uniforms.amount;
  return sample_content(uv + (uv - 0.5) * wave);
}
```

- `shade` gives the color of the stage at `uv`, from (0, 0) at the top left to (1, 1). `sample_content(uv)` is the
  finished picture with its characters and Kuroko's effects, `nsh.time` counts seconds, `nsh.size` is the stage's size.
- `uniforms.amount` is the `intensity`. It rises from 0 and falls back to 0, over the `duration` where there is one: at 0
  the stage has to look untouched.
- An effect covers the stage, not the dialogue. Of several, each works on the result of the one before, by name. With
  `on=rin` it has only her: `uv` goes over her picture, and what is outside of her has an alpha of 0.
- `kuroko check` compiles it, for the web as well, and reports a mistake with its line. An effect cannot be called like
  one of Kuroko's. `kuroko render` draws the stage with it.
- Over a video it has the characters and all else, but not the video. In a browser without WebGPU the stage it gets has
  nothing that is turned, mirrored or blended, so do not let the story depend on it.
- Keep it quiet: words are read over it, and flicker makes people ill.

## Transitions of the game's own

`assets/transitions/ink.wgsl` is `@bg roof transition=ink(1s)`, and `@cg` takes it as well:

```wgsl
// The new picture comes in from the left with a soft edge.
fn shade(uv: vec2f) -> vec4f {
  let edge = smoothstep(uv.x - 0.1, uv.x + 0.1, nsh.progress * 1.2 - 0.1);
  return mix(sample_from(uv), sample_to(uv), edge);
}
```

- `sample_from` is the picture before and `sample_to` the one after; `nsh.progress` goes evenly from 0 to 1. At 0 all of it
  has to be the first, and at 1 the second.
- It changes the background, with the characters standing before it.
- `kuroko check` compiles it. One with a mistake, or without a file, is a dissolve of the same length.

## Weather of the game's own

`assets/particles/embers.yaml` is `@fx embers intensity=0.7`. It can start from `rain`, `snow`, `sakura` or `dust` and say
what is different:

```yaml
like: dust
amount: 160                      # at full intensity, up to 2000
move: [0.02, -0.12]              # heights of the stage in a second, to the right and down
color: ["#ff9a3c", "#ffd27a"]    # one, or two that they are between
glow: true                       # they light what is behind them
```

| Key | What it is |
|---|---|
| `shape` | `streak` (a line along its way), `flake`, `petal` or `mote`, for pieces without a picture |
| `pictures` | Up to three in `assets/particles/`, of which the pieces have one each, in place of `shape` |
| `amount`, `size`, `opacity` | How many, how high in heights of the stage, how clear. A pair is the range they are in |
| `move`, `speed` | Where they go, and the factors on it that make some slower |
| `sway`, `sway_time` | How far they swing to both sides, and how long that takes, such as `6s` |
| `spin`, `tumble` | How fast they turn, in degrees a second; whether they show their edges |
| `depth` | From -3, far behind, over 0, where the characters stand, to 0.9, right at the reader. The camera moves near ones more |
| `glint`, `glow` | How much they twinkle, 0 to 1; whether they add their light |

Studio shows each change to the file at once.

## The icon

`"icon": "assets/ui/icon.png"` in `kuroko.json` is the picture of the exported game: on the program and its window, on
the page's tab and on a phone's home screen. Any picture in `assets/` will do; a square one of 512 pixels or more stays
sharp everywhere. One that is not square gets clear edges. Without it the game has Kuroko's.
