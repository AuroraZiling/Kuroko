# Commands

Every command takes the game's folder (default: the current one) and `--json`, which prints one JSON document on
stdout. The same input prints the same output. Exit codes: 0 well, 1 the game has a problem, 2 the command could not run
(with `--json`: `{ "ok": false, "error": "…" }`).

| Command | Does |
|---|---|
| `kuroko init <dir> [--title …] [--id …]` | Starts a game from a short, finished story. `--empty` begins with one scene instead |
| `kuroko check [dir]` | Finds problems in scripts, cards, theme, assets and `ui/` |
| `kuroko graph [dir]` | Labels, the ways between them, their conditions, endings |
| `kuroko playtest [dir] --sweep` | Tries every option; which endings are reached, and by which route |
| `kuroko playtest [dir] --route 0,2,1` | Plays one way; the numbers are options of the menus in order, from 0 as written. `--returns` takes the results of its calls, `--rolls` the numbers of its `@random`, `--set affection.rin=5` starts it with other values |
| `kuroko render [dir] --scene ch01 --beat <place> --out frame.png` | Takes a picture of the stage at a beat |
| `kuroko freeze-ids [dir]` | Writes an id over every beat that has none |
| `kuroko i18n extract [dir]` | Writes the texts to translate into `locales/<language>.json`. `--lang ja,zh-CN` names languages, `--menu` adds the words of the player's menus |
| `kuroko i18n export [dir] --lang ja --out ja.csv` | A translation for a spreadsheet, or as `.po` for a translator's program |
| `kuroko i18n import [dir] --lang ja --from ja.csv` | Takes it back in, and says what it lost on the way: [translations.md](translations.md) |
| `kuroko voice script [dir] --out <folder>` | What each voice actor reads, with the names their files get. `--missing` leaves out what is recorded |
| `kuroko voice import [dir] --from <folder>` | Takes recordings into the game |
| `kuroko psd <file> [dir] [--character rin]` | Makes a character of the layers of a PSD file: [staging.md](staging.md) |
| `kuroko model <character> [dir] [--from Rin.inp]` | Says what is in the model of a character, after taking one in for them: [models.md](models.md) |
| `kuroko stats [dir]` | Counts what there is to read, by scene, character and language |
| `kuroko export [dir] --target web --out <dir>` | A folder to give to players. Also `windows`, `macos`, `linux` |
| `kuroko export [dir] --patch-from <export> --key <file> --out <dir>` | A pack with what changed since an export: a patch, or with `--extra <id>` extra content |
| `kuroko release [dir] --target windows,web --out <dir>` | The archives of a version, and with `--key <file>` what tells installed games of it |
| `kuroko keys <path>` | Makes the pair of keys that signs updates and packs: for the author to run and keep |

## `check --json`

```json
{
  "ok": false, "errors": 1, "warnings": 4,
  "diagnostics": [
    { "code": "KRK-E003", "severity": "error", "message": "…", "file": "scenes/ch01.scene.md", "line": 42, "col": 24,
      "span": { "start": 1310, "end": 1318 }, "help": "did you mean `#stay`?" }
  ],
  "unresolved_assets": [],
  "ui": { "status": "checked" }
}
```

| Code | Means |
|---|---|
| `KRK-E001` | Cannot be read: syntax, an unknown directive or option, a mistake in `directives.yaml`, an effect that does not compile, a file that is not UTF-8 |
| `KRK-E002` | A variable that is not declared, or of another type; a `local.` value that is not there on every way |
| `KRK-E003` | A jump or a call to a label or scene that does not exist |
| `KRK-E004` | A character, a `@call` target, a record, an entry of the glossary or a font of the theme that does not exist |
| `KRK-E005` | The story loops without asking the player, or calls itself without end (from `playtest`) |
| `KRK-W001` | Art, sound, a font, an outfit's picture, a voice, what an entry of the glossary says, or a screen that does not exist yet |
| `KRK-W002` | A label nothing leads to |
| `KRK-W003` | A way that ends without an ending, or a call that never comes back |
| `KRK-W004` | A line longer than its box holds: 256 columns, 192 where a scene begins in `bubble`, 512 in `nvl`. A Chinese, Japanese or Korean letter counts as two |
| `KRK-W005` | A text that is not translated, or was translated from other words; a language file nobody can choose |
| `KRK-W006` | What a card says of its model that the model does not have, or a model that cannot be shown: [models.md](models.md) |
| `TS…`, `nsh-…` | A problem in `ui/*.tsx` |

`ui.status` is `none` without screens, and `skipped` with a `reason` where the `nsh` command is not installed: say so
rather than calling the screens checked.

## `graph --json`

`entry` is where the story begins. Each of `nodes` is a label with its `scene`, `label`, `title`, `file` and `line`, how
many `beats` it has, its `endings`, and whether it is `reachable`, a `dead_end`, or `returns` to a call. Each of `edges`
leads `from` one `to` another, and `kind` says how: `jump`, `choice` with the `option`, `call`, or `fallthrough` where a
label goes on into the next. `conditions` are those on the way, the outermost first, and `effects` what the option sets
before it leads there.

## `playtest --json`

A sweep has `endings` (each with `reached`, a `route` to replay it, and `playthrough`: more than 1 when it needs what an
earlier playthrough left in `persistent.`), `unreached` labels, `silent_ends`, and `complete`: false when the story was
too large to try everything. Then what was not reached is no proof of a mistake: check it with a `--route`. A sweep
stops once every ending is reached: `beats_reached` below `beats` can be a line that only a later playthrough shows. A
route has its `steps`, line by line with the options that were open, the `ending`, and the `vars` at the end: read it to
judge pacing and continuity. One that is too short exits 1 and says in `stopped` that it ends at a menu; the options there
are its last step, so a route can be found one menu at a time.

Calls return their `mock_return`. Where the story goes by the result, a sweep tries the `other_mock_returns` as well, and
both values of a `bool`. An ending that needs one of those has `returns`, the results of the calls on its way in turn:
replay it with `--route 0,1 --returns '[true, 3]'`. Calls after the last of them return their mocks. A `notices` entry
that names `other_mock_returns` says that only the mock was there to try: what is unreached may be behind another result.

Where the story goes by an `@random`, a sweep tries every number, or 100 of a longer range with both ends, and then says
so in `notices`. An ending that needs a certain one has `rolls`, in turn: `--route 0 --rolls 6,2`. Rolls after the last of
them give the lowest they can.

A game with `replays` ([look.md](look.md)) has them played as well: `replays` says of each whether it gets to its end, and
the `problem` where it does not.

## `render`

Draws the stage as the player sees it at a beat, once everything is in its place: background, characters, camera and
effects, without the dialogue box or the HUD. It needs no window and no Studio. `--beat` is a frozen id, a label, or a
line of the scene's file, and the first beat when it is left out; `--width` is the picture's (default: the stage's own).

```json
{ "ok": true, "out": "frame.png", "width": 1920, "height": 1080, "scene": "ch01", "label": "start", "line": 30,
  "beat": "ch01_b004", "speaker": "Haru", "text": "…", "exact": true, "notices": [] }
```

`exact` is false when no way through the story leads to the beat: variables and the stage are then a guess. Missing
pictures are drawn as the same storyboard cards the player shows, and a card stands in for a video. Movements that play
once are at their end; what repeats, and pictures that move, are as they start.

## `stats --json`

`unit` says what `count` counts: `words`, or `characters` in Chinese and Japanese. `total`, each of `scenes`, `speakers`
(without a `name` it is the narrator) and `languages` have a `count`, their lines and the `minutes` it takes to read
them. Tags and variables are not counted. All routes are in it, so one playthrough has less. `to_voice` is how many lines
are to have a voice, by the scripts and the cards, and `voiced` how many have a recording.

## `psd`, `model` and `voice import --json`

- `psd`: `files` that changed, the `expressions`, `outfits` and `poses` it has, names that are `gone` from the drawing and
  stay on the card, and `left_out`: read that one ([staging.md](staging.md)).
- `model`: `kind`, whether players `everywhere` can show it, and `has`: its `motions` with their `seconds`,
  `expressions`, `skins`, `parameters` with `least`, `usual` and `most`, and what moves the `mouth` and the `blink`.
  `problem` says why one cannot be shown.
- `voice import`: `taken`, the `earlier` takes it passed over, the `unknown` files that belong to no line, and how many
  lines are still `missing`.

## Freezing

Run `kuroko freeze-ids` once text goes to voice actors or translators, or players have saves to keep. It never changes an
id that exists, and running it again only covers new beats.

## `i18n extract --json`

`files` has one entry per language: `language`, `file`, `changed`, `offered` (players can choose it), and how many
`texts` there are, `translated`, `missing`, `outdated`, and `unused`. Running it again never loses a translation. It
exits 1 and leaves the file alone when beats have no id (`unfrozen` lists the files) or a file cannot be read
(`diagnostics`). [translations.md](translations.md) describes the files.

## Exporting

`export`, `release` and `keys`, the settings `export` and `updates` of `kuroko.json`, and packs:
[releasing.md](releasing.md).
