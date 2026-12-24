# Characters who are models

A character can be a model that moves instead of pictures: it breathes, blinks and talks by itself, and does something for
each expression, pose and outfit. Scripts stay the same: `@show rin/smile pose=lean outfit=uniform`.

| Made with | File | Who sees it |
|---|---|---|
| Inochi2D | `.inp`, `.inx` | Everybody |
| Live2D | `.model3.json` and what it names | Players that were [built for it](#live2d-and-spine) |
| Spine 4.2 | `.skel` or `.json`, with an `.atlas` of the same name and its pictures | Players that were built for it |

Everybody else sees the pictures of the card, as they do in a browser without WebGPU and while a model cannot be opened. So a
character with a Live2D or Spine model keeps its pictures, and `kuroko check` lists the ones that are missing. One of
Inochi2D needs none, but gets a card with their description where the stage is drawn without a graphics card.

## Taking one in

`kuroko model rin <dir> --from Rin.inp`, or `character_model` with `from`, copies the model with all that belongs to it to
`assets/models/` and names it in the card. Without `--from` it says what is in the model of a character: motions,
expressions, skins, each parameter with its range, and what it found to move the mouth and the eyes. Look there first, and
use those names as they are.

A model of several files has a folder of its own, `assets/models/rin/`: everything in that folder goes into an export.

## On the card

```yaml
model:
  file: assets/models/rin.inp
  idle: breathe
  expressions:
    smile: { motion: grin, end: stay }
    shy: { parameters: { Blush: 1, Head.x: -0.4 } }
  poses:
    wave: hello
  outfits:
    uniform: { skin: winter }
```

- `idle` goes on for as long as they are there. Everything else lies over it.
- An expression that is not listed has the motion, or the expression of the model, that is called the same. Poses and
  outfits do nothing without a line here. The first of each is how the model is at rest.
- A look is the name of a motion, or `motion`, `parameters` and `skin` together. `end` says what comes after the motion:
  `rest` goes back (without it), `stay` keeps the last picture, `repeat` begins again.
- `parameters` are held at these values as long as they look so. For a Spine model an animation stands in for a parameter:
  it is held at that part of its length, from 0 to 1.
- An outfit, a pose and an expression go together. Where they disagree, the expression counts.
- They still need `expressions:` on the card for scripts to name them. A `placeholder` says what each should show.

The mouth follows the voice, or moves while a line without one is written, and the eyes blink every few seconds. The model
says what moves them, or else the names do: a parameter with `mouth` and `open` in it, those with `blink`, or with `eye` and
`open`. Where that is wrong, say it:

```yaml
model:
  file: assets/models/rin.inp
  mouth: [Jaw]
  blink: [{ parameter: Lid L, from: 1, to: 0 }, { parameter: Lid R, from: 1, to: 0 }]
```

`from` is shut for a mouth and open for an eye. Without them it goes from what the model has at rest to the far end.

`kuroko check` compares the card with the model: `KRK-W006` is a motion, parameter or skin it does not have, a look that does
nothing, or a file that cannot be shown. It looks into models of Inochi2D; Studio also into the others if it was built for
them.

What is on the stage for pictures works for models: places, movements, colors, `@fx … on=rin`, saves and going back. A save
opens with the look that was there, without the motion that led to it. With less motion on, a model stands still. The face
beside the words is cut out of pictures, so give a model's character faces of their own (`face:` with `{expression}` in it).

In Studio, a character's page has the model with a moving picture of it, and everything on this page to choose from.

## Live2D and Spine

What plays these models is not open source and is not in Kuroko. The author of the game gets it, and the licence for it,
from Live2D or Esoteric Software. Do not fetch either, or accept their terms, for them: tell them this.

- **Live2D**: the Cubism Core library comes with the Cubism SDK for Native, under Live2D's own agreement. Publishing a game
  with it can need a publication licence, and one that others put their own models into needs a special one. Terms:
  <https://www.live2d.com/en/sdk/license/>.
- **Spine**: whoever publishes the game needs a Spine Editor licence, and the game carries the notice of the Spine Runtimes.
  Terms: <https://esotericsoftware.com/spine-runtimes-license>.

Then, in a checkout of Kuroko:

1. In `crates/kuroko-stage-gpu/Cargo.toml`, name what is wanted: `default = ["live2d"]`, `["spine"]`, or both. Studio, the
   players of `kuroko export` and pictures of `kuroko render` made from this checkout have it from then on.
2. For Live2D, put the library beside the program: `Live2DCubismCore.dll`, `libLive2DCubismCore.dylib` or
   `libLive2DCubismCore.so`. `KUROKO_LIVE2D_CORE` names it at another place while the game is made. An export does not copy it:
   put it beside the game's program, if the licence allows it. It is never taken out of a game's own folder.

Without the library, or without the feature, the game plays on with the pictures of its cards.

Live2D models play on desktops, not on the web. Their hair and clothes swing much as in Live2D's own viewer, not exactly so,
and blend modes that are new in Cubism 5.3 look like normal ones.
