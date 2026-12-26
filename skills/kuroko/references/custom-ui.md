# Screens and functions of the game's own

The player already has the title, dialogue, menus, HUD, saves, backlog, settings and gallery, all styled by
`theme.json` ([look.md](look.md)): colors, fonts, pictures for the boxes and where the dialogue stands need no code. Write
TSX for what is special to the game: a name to enter, a map, a puzzle, or a part of the player that has to be laid out
in another way.

A call leaves the story, gets JSON, returns JSON, and the story goes on. Declare it, and `check` and `playtest` know it
before the screen exists:

```json
{
  "calls": {
    "ui:NameInput": {
      "kind": "ui",
      "module": "./NameInput.tsx",
      "args_schema": { "maxLength": { "type": "int", "optional": true } },
      "returns_schema": { "type": "string" },
      "mock_return": "Yuma"
    },
    "logic:roll_check": {
      "kind": "logic",
      "module": "./logic.ts",
      "args_schema": { "dc": { "type": "int" } },
      "returns_schema": { "type": "bool" },
      "mock_return": true
    }
  }
}
```

```markdown
@call ui:NameInput(maxLength=12) -> player.name
@call logic:roll_check(dc=12) -> passed
```

Types are those of variables, and three more that a script writes as a text: `asset`, with the `kind` of it (`bg`, `prop`,
`bgm`, `se` and so on), `character` and `label` (`"night2#boxes"`). `check` knows what these name: a missing file is an
unresolved asset, a wrong character or label an error. A call that returns something needs a `mock_return`: `playtest` uses it, and so does the
player while the screen is missing. Where the story goes by the result, list the others that matter too, such as
`"mock_return": "lost", "other_mock_returns": ["won", "fled"]`: a sweep tries them all, or it calls what is behind them
unreached. Of a `bool` it tries both without that.

### In a file of its own

A screen that writers use often is better declared beside its module, with names for people. `ui/extensions.json` lists
the file; nothing is looked for in folders, and both ways can stand side by side:

```json
{ "components": ["./Tuner/component.json"] }
```

```json
{
  "id": "ui:Tuner",
  "kind": "ui",
  "name": "Tuner",
  "description": "The green receiver. What it stays on is what is heard.",
  "module": "./Tuner.tsx",
  "args_schema": {
    "night": { "type": "int", "editor": { "label": "Night", "options": [1, 2, { "value": 3, "label": "The third" }] } },
    "cover": { "type": "asset", "kind": "bg", "optional": true, "editor": { "advanced": true } }
  },
  "returns_schema": { "type": "string" },
  "results": [{ "value": "numbers", "name": "The numbers" }, { "value": "static", "name": "Noise" }]
}
```

- `module` is relative to this file, and stays in its folder. The script calls it as before: `@call ui:Tuner(night=3) -> heard`.
- `results` are what it can return, by name. The first is its mock, the others are tried by a sweep, and Studio offers all
  of them under "Simulate result".
- `editor` says how Studio asks for a value. It changes nothing of what the value is or what `check` takes. The same hints
  stand in inline `calls` too:

| In `editor` | |
|---|---|
| `label`, `help` | What it is called, and a line below it |
| `control` | `text`, `multiline`, `number`, `slider` (needs `min` and `max`), `switch`, `select` and `multi-select` (need `options`), `color`, `image`, `audio`, `character`, `label`, `variable`. Without one it follows from the type |
| `options` | What can be chosen: values, or `{ "value": …, "label": … }` |
| `min`, `max`, `step` | Of a number |
| `advanced` | Seldom needed: it stands in a fold |

### Content that writers add to

What a screen shows many of, the stations of a radio or the pieces of evidence, belongs in files and not in its code. The
call declares a collection:

```json
{
  "calls": {
    "ui:Radio": {
      "kind": "ui",
      "module": "./Radio.tsx",
      "args_schema": { "first": { "type": "ref", "collection": "stations", "optional": true } },
      "returns_schema": { "type": "string" },
      "mock_return": "music",
      "other_mock_returns": ["static"],
      "collections": {
        "stations": {
          "name": "Stations",
          "display": { "title": "name", "thumbnail": "cover" },
          "fields": {
            "name": { "type": "string" },
            "at": { "type": "int", "editor": { "label": "Place on the dial", "min": 540, "max": 1700 } },
            "words": { "type": "string", "localized": true, "multiline": true },
            "cover": { "type": "asset", "kind": "ui", "optional": true },
            "related": { "type": "list", "items": { "type": "ref", "collection": "stations" }, "optional": true }
          }
        }
      }
    }
  }
}
```

Each record is one file, `data/stations/music.yaml`:

```yaml
id: music
order: 1
name: The orchestra
at: 830
words: A dance orchestra, very far away
```

- `id` is what scripts and other records call it. It stays when the title, the order or the file's name changes. Two files
  of one id are an error. `order` says which comes first.
- A field has the types of an argument, and `localized` when players read it: it is then translated like a line
  ([translations.md](translations.md)). `multiline` is for longer texts.
- A `ref` is the id of a record, as an argument and in another record: `@call ui:Radio(first="music")`. `check` calls an
  id that no record has an error. A picture that does not exist yet is an unresolved asset, as anywhere.
- The screen reads all of it: `props.records("stations")` has the records in their order, each text in the player's
  language, and for an asset its `key` and `src`, which is `null` while there is none. They are only to be read.
- Give the story a record's `id`: `props.complete(station.id)`. What the screen can return beside those, `"static"` here, is
  in the mocks as well.
- A second call that shows the same collection has `"stations": { "from": "ui:Radio" }` in its `collections`.
- To add one: write its file, add its id to `other_mock_returns`, give it an `@elif` before the `@else` in the scenes, and
  `kuroko playtest --route … --returns '["pilot"]'`. No code changes.

## A screen

`ui:Name` shows the default export of its module, a component of [Native Shell](https://nsh.dev):

```tsx
import { signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import type { CallProps } from "kuroko/ui";

export default function NameInput(props: CallProps) {
  const name = signal("");
  return (
    <View class="w-96 gap-4 rounded-(--radius-lg) bg-card p-6">
      <Input autoFocus autoCorrect={false} accessibilityLabel="Your name" value={name()} onChange={({ value }) => name.set(value)} />
      <Button disabled={name().trim() === ""} onPress={() => props.complete(name().trim())} class="h-11 bg-primary">
        <Text class="text-primary-foreground">Done</Text>
      </Button>
    </View>
  );
}
```

- `props.args`: the arguments. `props.variables`: the story's variables, to read. `props.complete(value)`: ends the
  call; a value that does not fit `returns_schema` leaves the screen open. `props.language`: the language the story is
  told in, such as `ja`, for words of the screen's own. `props.asset(kind, key)`: where the picture or sound of an `asset`
  argument is, for `<Image src>`; `null` while there is none.
- A component runs once. Read signals and props inside the JSX; do not take props apart.
- The screen stands over the dimmed stage. Lay it out for 1280 × 720; the player scales it.
- Colors come from the game's theme: `bg-card`, `text-card-foreground`, `bg-muted`, `text-muted-foreground`,
  `border-border`, `bg-primary`, `text-primary-foreground`, `outline-ring`, `rounded-(--radius)`.
- `props.reach(run, options)` puts a control within reach of a game controller, and `props.say(text)` reads something
  aloud: see below.
- Pictures and fonts of a screen's own are files in `ui/` that it imports: `import map from "./map.png"` for
  `<Image src={map} />`, `import brush from "./Brush.ttf"` for `style={{ fontFamily: brush }}`. Every export has them.
- Every screen has a way out by keyboard and by touch.

### With a controller, and read aloud

The player cannot see what a screen is made of, so the screen says which of its controls a game controller goes to. Call
`reach` once for each, in the body of the component, and spread its `props` on the control:

```tsx
const dial = signal(50);
const turn = props.reach(() => {}, {
  slide: (by) => dial.update((at) => at + by),   // left and right change it
  label: () => "Dial",
  state: () => `${dial()} percent`,
});
const done = props.reach(() => props.complete(dial()), { label: () => "Done" });
// …
<Button {...done.props} onPress={done.press} class={`h-11 bg-primary ${done.marked() ? "outline-2 outline-ring" : ""}`}>
  <Text class="text-primary-foreground">Done</Text>
</Button>
```

- `marked()` is true while a controller is at the control: show a ring then.
- `label` and `state` are what is heard by players who have the game read aloud. Say what the screen is about, and what
  happens on it, with `say`. It does nothing for everybody else.
- The parts of the player below have `reach` and `say` too. `actions()` in them need `reach` as well.

## A function

`logic:name` runs the export `name` of its module with the arguments, and may be `async`:

```ts
export function roll_check({ dc }: { [name: string]: unknown }): boolean {
  return Math.ceil(Math.random() * 20) >= (dc as number);
}
```

The result is stored in the story, so going back and loading never roll again. A player who goes back passes over the
call; reading on from before it runs it anew.

## The parts of the player

A file with one of these names takes the place of a part. No manifest names it, and the others stay as they are:

| File | In place of | Its props |
|---|---|---|
| `ui/TitleScreen.tsx` | The first screen | `TitleProps`: `title()`, `version`, `picture`, `actions()` |
| `ui/DialogueBox.tsx` | The box with name, words and quick actions | `DialogueProps`: `speaker()`, `face()`, `words(style)`, `text()`, `finished()`, `read()`, `opacity()`, `actions()` |
| `ui/ChoiceList.tsx` | The options of a menu | `ChoiceProps`: `options`, each with `text`, `words(style)`, `enabled`, `hint`, `chosen`, `fallback`, `choose()`; `time()` |
| `ui/GameMenu.tsx` | The menu with saves, settings, backlog, gallery, map and glossary | `MenuProps`: `page()`, `pages()`, `content()`, `inStory()`, `close()`, `toTitle()`, and what pages of its own need |
| `ui/HudOverlay.tsx` | The values in the corner | `HudProps`: `readouts()`, the `hud` items of `theme.json` with their `label` and `value` as they are now. It shows them and changes nothing |
| `ui/SpeechBubble.tsx` | A bubble of `@mode bubble`, which the player puts beside who speaks | `BubbleProps`: as `DialogueProps`, without `face()` and `actions()`; `tail()` says where its tail goes |
| `ui/ChatScreen.tsx` | The conversation of `@mode chat` | `ChatProps`: `messages()`, each with `speaker`, `own`, `words(style)`; `others()`, `finished()`, `opacity()` |

All of them get `variables()`, `language()` and `room()` (`width`, `height`, `compact` on an upright phone). Every prop is
described in `.kuroko/ui/kuroko-ui.d.ts`, which `kuroko check` writes.

```tsx
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import type { DialogueProps } from "kuroko/ui";

export default function DialogueBox(props: DialogueProps) {
  return (
    <View class="absolute inset-x-0 bottom-0 gap-2 bg-dialogue px-16 py-8">
      <Text class="text-lg text-primary">{props.speaker()?.name ?? ""}</Text>
      {props.words()}
      <View class="flex-row justify-end gap-2">
        <Each of={props.actions()} key={(action) => action.id}>
          {(action) => (
            <Button accessibilityLabel={action().label} disabled={!action().enabled} onPress={() => action().run()} class="px-3 py-2">
              <Text class="text-sm text-dialogue-foreground">{action().label}</Text>
            </Button>
          )}
        </Each>
      </View>
    </View>
  );
}
```

- They show and they call; they decide nothing. The story changes variables; a screen that should change one is a
  `@call` that returns a value.
- `actions()` are buttons with their words in the player's language. Offer all of them: they are the only way to save,
  load and leave by touch. The keys work without them.
- Put `words()` where the text belongs, once. It is written at the player's speed, with the second language under it.
  `text()` is only for measuring.
- `words()` have the size and the font the player reads in, up to twice the theme's: let the box grow, or scroll. Give
  the box the `opacity()` they set.
- `content()` is the open page as the player draws it: put it in a frame of your own, or build the page from `saves()`,
  `backlog()`, `gallery()`, `map()`, `glossary()` and `preferences()`. A page of saves shows each one's `note` and whether
  it is `locked`, changes them with `mark()`, and has `save()`, `load()` and `remove()`. `replay(index)` plays a scene
  of the gallery again, `revisit(id)` goes to a part of the map, `playMusic(key)` plays a piece and `playMusic(null)`
  ends it. `setPreferences()` changes settings at once.
- `face()` is `null` or a function that draws the face of who speaks as a square: `{props.face()?.(120)}`.
- `time()` is what is left of a choice with a limit, as `seconds` and as `part` from 1 to 0, else `null`. Show it, and
  which option is the `fallback`. The player counts, and chooses it at the end.
- Stay above the HUD and the dialogue by the `room()` there is, not by fixed numbers.
- A part that throws gives way to the player's own, so that a mistake never ends a game. Look at the result: play it.
- Studio's stage shows the player's own parts; the game's are in the window that Play opens.

## Checking

`kuroko check` type-checks `ui/` with the `nsh` command and reports its findings with the others, in place. What it
generates is in `.kuroko/`, which does not belong in version control.

A release of Kuroko brings the `nsh` that fits it, with its type checker, so nothing has to be installed. `KUROKO_NSH`
names another one.
