# Translations

A game is written in one language and can be read in many. The scripts stay as they are; each other language is one file,
`locales/<language>.json`.

1. Finish the text, then `kuroko freeze-ids`: a translation belongs to a beat's id.
2. In `kuroko.json`, `locales.default` is the language of the scripts and `locales.supported` lists every language players
   may choose, that one included: `"locales": { "default": "en", "supported": ["en", "ja", "zh-CN"] }`.
3. `kuroko i18n extract` writes a file for each of them, or brings it up to date. `--lang ja` does one that is not offered
   yet.
4. Fill in every empty `""`.
5. `kuroko check --json`: `KRK-W005` says what is missing, outdated or not offered.

```json
{
  "schema_version": 1,
  "language": "ja",
  "names": { "Rin": "凛" },
  "titles": { "The Last Lamp on Lantern Hill": "灯籠坂の最後の灯" },
  "hud": { "Rin": "凛" },
  "hints": { "She isn't sure you mean it": "本気かどうか、伝わっていない" },
  "beats": {
    "ch01_post_office_003": {
      "speaker": "Rin",
      "source": "You came. {w=0.3}I had you down as somebody who'd {wave}mean{/wave} to come.",
      "text": "来たんだ。{w=0.3}来る{wave}つもり{/wave}で終わる人だと思ってた。",
      "voice": "ja/rin_003"
    },
    "ch01_post_office_009": {
      "options": [{ "source": "Take the letter", "text": "手紙を受け取る" }]
    }
  },
  "glossary": {
    "mill": { "source": "It has stood still since the flood.", "text": "洪水のあと、ずっと止まったままだ。" }
  }
}
```

- Change `text`, the words on the right in `names`, `titles`, `hud` and `hints`, and `voice`. `speaker` and `source` come
  from the scripts and are written anew each time.
- Use the tags of the source, where they belong in the new sentence. Keep every `{{variable}}`. Staging inside a line
  (`{do: …}`) happens in any case; put the tag where it should happen, or leave it out and it keeps its share of the line.
- `{term:mill|the mill}` keeps its key: `{term:mill|水車小屋}`. What the entries say is in `glossary`, their titles are in
  `titles`.
- Localized fields of the game's own content are in `records`, by collection, record and field:
  `"stations/music/words": { "source": "…", "text": "…" }`. Another title or order of a record changes nothing there.
- `voice` names a clip under `assets/audio/voice/`, as scripts do. Empty, the script's own is played, or
  the one that lines find by themselves, in this language first ([staging.md](staging.md)).
- `was` appears when the script's line has changed since: it holds the old one. Look at the translation again, then delete
  `was`. Players get the old translation meanwhile.
- `unused` keeps translations of lines the game no longer has. They come back with the line.
- Text that is not translated is shown in the scripts' language, so a game can ship half translated.
- `"name"` beside `"language"` is what the language calls itself, for one Kuroko does not know.

## With a spreadsheet or a translator

`kuroko i18n export <dir> --lang ja --out ja.csv` writes the same texts as a table, `--out ja.po` for programs that
translators use. `kuroko i18n import <dir> --lang ja --from ja.csv` takes the translations back in. It never empties a
text, and says which ones lost a variable or a tag, or were made from words the script no longer says.

| Column | Has |
|---|---|
| `kuroko 1` | The key of the text, which finds it again: do not change it. The number is the version of the columns |
| `where` | The scene and the line |
| `speaker` | Who says it |
| `source` | The words of the script |
| `translation` | The translation: the column to write in |
| `state` | `missing`, `outdated` or `done`. Write `done` where an outdated translation is still right |

Save it as CSV in UTF-8. In a PO file the key is `msgctxt`, and an outdated text is `fuzzy`.

Agents have `translation_read` and `translation_write` for the same ([agent-tools.md](agent-tools.md)), and Studio has a table
under Languages.

## Voices

1. `kuroko voice script <dir> --out scripts/` writes a sheet for each character who has lines: the id of each, the line
   before it, the expression, and what they say. `--lang ja` takes the translation, `--speaker rin` one of them, `--missing`
   only what has no recording.
2. Recordings are called after the id of their line: `ch01_003.ogg`, or `ch01_003_take2.wav` for a later take.
3. `kuroko voice import <dir> --from takes/` copies the last take of each into the game, where the line finds it by itself:
   it turns `auto_voice` on for that. It says which files belong to no line.

## In the game

A player starts in the language of their device if the game offers it, and changes it in the settings, in the middle of a
line too. There they can also have a second language shown small under the first: in the dialogue, the choices, full-screen
pages and the backlog. Saves belong to no language.

A screen of the game's own gets the language in its props ([custom-ui.md](custom-ui.md)). Text in pictures is not
translated.

Arabic, Hebrew, Persian and Urdu are read from the right: the menus and the dialogue turn around by themselves, the stage
does not.

## The words of the menus

The player's own menus speak English, Japanese, Simplified and Traditional Chinese, Korean, Spanish, French, German,
Brazilian Portuguese and Russian. For another language, or to call something by another name, a language file has `menu`:

```json
"menu": {
  "page.save": { "source": "Save", "text": "שמירה" },
  "gallery.count": { "source": "%{seen} of %{all}", "text": "%{seen} מתוך %{all}" }
}
```

- `kuroko i18n extract --lang he --menu` writes all of them, with the English words as `source`. Fill in `text`; what
  stays empty is what the player has itself, or English.
- Keep what stands as `%{seen}`: the player puts a value there. `check` finds one that is missing or unknown.
- The language of the scripts can have such a file too, with nothing but `menu`.
- Keep them short: the row of quick actions shows icons alone where its words do not fit.
