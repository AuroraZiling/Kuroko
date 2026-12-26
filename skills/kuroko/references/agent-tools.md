# Tools for agents

`kuroko-mcp <dir>` is an MCP server (stdio) for the game in `<dir>`. A client that starts servers from a file has it like
this:

```json
{ "mcpServers": { "kuroko": { "command": "kuroko-mcp", "args": ["path/to/game"] } } }
```

It reads the game's folder for every call, so it always answers with what is on disk. Write scripts with your own file
tools: the server changes nothing but assets, translations, the cards of characters it draws, and what Studio shows.

| Tool | Does |
|---|---|
| `project_overview` | Scenes, labels, characters with their expressions, outfits and poses, variables, calls, collections of content with their records, directives of the game's own, lore pages, entries of the glossary, how many problems. Start here |
| `lore_search` | What `world/*.md` and the cards say about something |
| `story_graph` | Labels, the ways between them, endings, dead ends: `kuroko graph` |
| `assets_unresolved` | Missing art and sound, each with its description and the files that would provide it |
| `scene_read` | A script with the line, speaker and frozen id of each beat |
| `scene_validate` | Checks a scene, a version of it you have not written yet, or the whole game |
| `playtest_run` | One route as the player reads it, with the `returns` of its calls and the `rolls` of its `@random`, or every way: `kuroko playtest`. `set` starts it with other values: `{ "affection.rin": 5 }` |
| `asset_register` | Copies a file into the game under its key: a `bg`, `cg`, `mask`, `prop`, `bgm`, `bgs`, `se`, `voice`, `video`, `font`, `ui` picture or `effect`; a `sprite`, `face` or `model` goes into the character's card as well |
| `character_from_psd` | Makes a character of the layers of a PSD file, or reads it again: [staging.md](staging.md) |
| `character_model` | What is in the model of a character, after taking one in for them: [models.md](models.md) |
| `story_stats` | How much there is to read, by scene, speaker and language, and how far voices and translations are |
| `translation_read` | The texts of a language with their `key` and `state`: ask for `missing` or `outdated` ones, or those of one scene. It gives 100 at a time |
| `translation_write` | Gives texts their translation by those keys, and says which variable or tag it lost |
| `voice_lines` | What each character has to say, the file its recording belongs in, and whether it is there |
| `voice_import` | Copies a folder of recordings, each called after the id of its line, into the game |

## Looking at the stage

While Kuroko Studio has the game open there are four more, and the client is told when they come and go:

| Tool | Does |
|---|---|
| `studio_get_focus` | What the person at Studio has in front of them: the workspace (`view`: `write`, `story_map`, `bible` or `look`), the open part of the Bible (`section`), scene, line, beat, selection, `unsaved` files, those of them in `conflicts`, whether they are `playing` |
| `studio_jump_to` | Opens a scene at a `line`, a `beat` or a `label`, and plays the stage there |
| `studio_capture_stage` | A picture of the stage as it is now. `show` is `stage` (the default, 1280 pixels wide or as `width` says), `words` or `window` |
| `studio_reload` | Makes Studio read the files at once, and says which had changed |

Text says what a line does; only a picture says whether it works. After changing how a moment looks:

1. `studio_get_focus`: where they are, and which files are `unsaved`. Leave those files alone, or ask first. One in
   `conflicts` was changed by another program too, and waits for them to choose a version: do not write it, and choose
   nothing for them.
2. Edit the script on disk, then `scene_validate`.
3. `studio_reload`, so that the next steps see the edit.
4. `studio_jump_to` the beat you changed.
5. `studio_capture_stage`, and look: are the characters in frame, does one hide another, is the right expression on? A
   framed text in place of a picture is a placeholder, not a mistake. With `"show": "words"` the dialogue box is on it
   too: is a face behind it, can the text be read?
6. Fix and go back to 2. Then `studio_jump_to` where they were in step 1: the `scene` and `line` of its `place`.

`stage` is drawn for the picture, on every system and also while Studio is minimized. `words` is the stage as it is in
Studio's window, and `window` all of that: both need the window on the screen.

They see their window move with every jump: look at the beats you changed, not at all of them. While they are `playing`
the game there is no jump and no picture; your edits reach the game they play all the same. Without Studio,
`kuroko render <dir> --scene <id> --beat <line> --out frame.png` draws the same stage without a dialogue box, and moves
nobody's window: [commands.md](commands.md).
