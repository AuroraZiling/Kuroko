---
name: kuroko
description: Write, stage, check, playtest and export visual novels made with Kuroko. Use for projects with a `kuroko.json`, for `.scene.md` scripts, character cards in `characters/*.yaml`, `theme.json`, `ui/extensions.json` and custom TSX screens, for translating a game (`locales/*.json`), and whenever the `kuroko` command or its MCP server is mentioned.
---

# Kuroko

A Kuroko game is a folder of text files. You write scripts in Markdown, the engine plays them the same way in the
player, in Studio and in `kuroko playtest`, and art that does not exist yet shows as a storyboard. So write the story
first, prove it with the commands, and add pictures and sound at any time.

```text
kuroko.json              title, id, entry scene, stage, sound, variables, languages, what players can go back to
theme.json               colors, fonts, menus, the dialogue box, the HUD, sounds of the interface
characters/<id>.yaml     a card per character: names, color, expressions, outfits
scenes/<id>.scene.md     the script
ui/extensions.json       what `@call` may call, or the component.json files that say so; ui/*.tsx are its screens, and the game's own title, menu and so on
directives.yaml          directives of the game's own, made of the ones every game has
animations/*.yaml        movements of the game's own
glossary/*.md            words of the story that players can look up
world/*.md               the lorebook: facts to keep consistent (never shipped)
locales/<language>.json  the texts in another language, by beat
assets/                  bg/ cg/ chars/ models/ props/ masks/ audio/{bgm,bgs,se,voice}/ video/ fonts/ ui/
                         effects/ transitions/ particles/
```

`.kuroko/`, `.cache/` and `dist/` are made by Kuroko and its Studio: read nothing from them, and commit none of them.

## Work in this loop

1. Read `kuroko.json`, the character cards and `world/`, then the scene you change. Reuse names, variables and keys
   that exist.
2. Edit the script.
3. `kuroko check --json` until `errors` is 0. Every diagnostic has a file, a line and a column.
4. `kuroko playtest --sweep --json` until `ok` is true: every ending is reached and nothing loops.
5. `kuroko playtest --route 0,1` to read one way through as the player gets it.
6. `kuroko render --scene <id> --beat <line> --out frame.png` after staging something, and look at the picture.

Exit codes: 0 all is well, 1 the game has a problem, 2 the command could not run. Report warnings you leave behind;
`KRK-W001` (missing art) is normal while a game is being written.

## When Studio has the game open

Somebody may be working on the same game in Kuroko Studio. It takes in what you write at once, on the page, on the
stage and in a game that is being played, so write a file whole, not in steps. If they have unsaved edits in the same
file, Studio shows them both versions and asks which to keep; the other one stays in `.cache/recovered/`, named by its time
and file. Until they have chosen, more edits of yours to that file only give them more to compare: work on another one.
`.cache/unsaved/` has their unsaved edits in case Studio ends too soon: leave it alone. Studio keeps nothing about the
story anywhere else.

With the MCP server `kuroko-mcp` you can ask what they are looking at, go to a beat and get a picture of the stage with the
dialogue on it: [agent-tools.md](references/agent-tools.md) has the steps.

## Read what you need

| Work | Page |
|---|---|
| `kuroko.json`: declaring variables, where the game begins, the stage, the sound; pages of the lorebook | [project.md](references/project.md) |
| Writing or changing a script; parts that are called, chance, time limits, the glossary | [scene-script.md](references/scene-script.md) |
| Characters, their clothes, faces and layers, PSD files, props, pictures, sound, voices, camera, placeholders, directives of the game's own | [staging.md](references/staging.md) |
| Characters who are models of Inochi2D, Live2D or Spine | [models.md](references/models.md) |
| Colors, fonts, where the parts of the screens are, the dialogue box and the face in it, the gallery, scenes to play again, the players' map of the story, the icon, effects of the game's own | [look.md](references/look.md) |
| Commands, their JSON, diagnostics | [commands.md](references/commands.md) |
| Exports and their size, releases, updates, patches, extra content | [releasing.md](references/releasing.md) |
| A screen or function of the game's own (`@call`), or its own title, dialogue, choices, menu, HUD, bubbles or chat | [custom-ui.md](references/custom-ui.md) |
| The MCP tools, and seeing the stage through Studio | [agent-tools.md](references/agent-tools.md) |
| Other languages: extracting, translating, spreadsheets, checking, the words of the menus; recording voices | [translations.md](references/translations.md) |

## Rules

- Scripts have no code. Logic is `@set`, `@random`, `@if` and small expressions; what needs more is a `logic:` function.
- Write what comes more than once as a label of its own and `@call` it.
- Declare every variable in `kuroko.json` with its type and default before a script uses it
  ([project.md](references/project.md)).
- Give a missing picture a description in quotes. It is the storyboard the player sees and the brief for the artist.
- Never edit or reuse an `<!-- @id … -->` line: saves and translations hold on to it. Move it with its beat.
- Every way through the story ends in `@ending`, a jump, or `@return`. In a label that is called, `@return` goes back.
