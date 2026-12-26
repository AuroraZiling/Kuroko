# The settings of a game

`kuroko.json` says what the game is, where it begins, and what the story counts:

```json
{
  "schema_version": 1,
  "id": "com.example.lantern-hill",
  "title": "The Last Lamp on Lantern Hill",
  "version": "1.0.0",
  "entry_scene": "ch01_post_office",
  "entry_label": "start",
  "stage": { "width": 1920, "height": 1080, "fit_mode": "letterbox" },
  "audio": { "voice_ducking_db": -6, "voice_interrupt_on_advance": true, "auto_voice": false },
  "variables": {
    "player.name": { "type": "string", "default": "Yuma" },
    "affection.rin": { "type": "int", "default": 0 },
    "has_letter": { "type": "bool", "default": false },
    "items": { "type": "list", "default": [] }
  },
  "persistent_variables": {
    "clears": { "type": "int", "default": 0 }
  },
  "locales": { "default": "en", "supported": ["en", "ja"] }
}
```

| Key | Says |
|---|---|
| `schema_version` | Always 1 |
| `id` | A name like `com.example.game` that no other game has. The saves are kept under it: never change it once players have the game |
| `title`, `version`, `icon` | What players see; `icon` is a picture in `assets/` ([look.md](look.md)). Raise `version` with each release |
| `entry_scene`, `entry_label` | Where a new game begins. The label is `start` without it |
| `stage` | Below |
| `audio` | Below |
| `variables`, `persistent_variables` | Below |
| `locales` | The language of the scripts, and all that players may choose: [translations.md](translations.md) |
| `gallery`, `music`, `replays`, `flowchart` | What players can go back to: [look.md](look.md) |
| `export`, `updates` | How it reaches players: [releasing.md](releasing.md) |
| `$schema` | An address for editors that know JSON Schema. Kuroko does not read it |

A key that is not listed is an error, so that a slip of the pen is found. Everything but `schema_version`, `id`, `title`,
`version` and `entry_scene` can be left out.

## Variables

Every variable has a `type` (`bool`, `int`, `float`, `string` or `list`) and the `default` a new game begins with. A name
can have parts, `affection.rin`, to keep together what belongs together. No name begins with `local`: that is for the
values of a call ([scene-script.md](scene-script.md)).

`variables` are part of a save and go back when the player goes back. `persistent_variables` last across playthroughs and
never go back. Declare those without a prefix, `clears`; scripts write `persistent.clears`.

## The stage

| Key | Without it | Says |
|---|---|---|
| `width`, `height` | 1920, 1080 | The size that places and pictures are measured on. Choose it before art is drawn |
| `fit_mode` | `letterbox` | The whole stage with bars beside it in a window of another shape. With `cover_safe` the background fills the window, and the characters stay where all of them can be seen |
| `auto_formation` | `true` | Characters without `at=` share the stage evenly. With `false` they stand in the middle |
| `auto_speaker_focus` | `true` | Whoever speaks is lit and the others dim |
| `dim_non_speaker_brightness` | 0.72 | How bright the others stay, from 0 to 1 |

## The sound

| Key | Without it | Says |
|---|---|---|
| `voice_ducking_db` | -6 | How much music and ambience drop while a voice is heard, in decibels from -60 to 0 |
| `voice_interrupt_on_advance` | `true` | Reading on cuts the voice off. Players can choose otherwise |
| `auto_voice` | `false` | Lines find their recordings by themselves: [staging.md](staging.md) |

## Content of the game's own screens

`data/<collection>/*.yaml` has the records that a call declares, one in a file: [custom-ui.md](custom-ui.md). Files of a
folder that no call declares are not read.

## The lorebook

A page in `world/` is Markdown about the story's world, for whoever writes it. It never goes to players. What stands at its
head helps `lore_search` find it:

```markdown
---
title: The post office
tags: [places]
keywords: [counter, clock, Haru's grandfather]
---

Closed since the spring. The clock over the counter stopped at seven, and nobody may say why before chapter 3.
```
