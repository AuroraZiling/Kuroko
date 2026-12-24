# Giving a game to players

## An export

`kuroko export <dir> --target windows --out dist/windows` makes a folder that runs without anything installed. It needs
no compiler and no source of Kuroko: the players come with the release, in `players/` beside the program, and one that is
not there is fetched once and checked against its signature. A release also brings the `nsh` command for games with
screens of their own; `KUROKO_NSH` names another one.

- A web export is a folder of static files for any web host. Browsers do not load it from disk; to try it, serve it
  (`npx serve dist/web`, `python -m http.server -d dist/web`).
- A desktop export is a folder with a program. A macOS app must be signed again on a Mac before it is given away.
  From Windows, give a game for Linux away as the archive that `kuroko release` makes: a zip made on Windows does not
  say what in it is a program.
- The `icon` of `kuroko.json` is on the program, its window and the page's tab ([look.md](look.md)).
- On Linux, reading aloud needs `spd-say` of Speech Dispatcher, which most desktops have. Without it the settings do not
  offer it. A game controller needs nothing.
- An export replaces an earlier export in the same folder and refuses any other folder with files in it.

### What goes along

Only what the game uses: a picture or a sound that no scene, card or theme names is left out, and `left_out` lists it.
Screens in `ui/` take what they import. What a screen names by its path in `assets/` in a way that nobody can see from
outside belongs into `keep`:

```json
"export": { "keep": ["assets/ui/map_*.png"], "webp": true, "pack": true }
```

| Setting | Does |
|---|---|
| `keep` | Paths in `assets/` that go along though nothing names them; `*` stands for anything |
| `webp` | Stores PNG pictures as WebP without any loss, where that is smaller |
| `pack` | Puts the assets of a desktop game into one file. It keeps the curious out, not the determined |

Pictures far larger than the stage are scaled down. Neither that nor `webp` changes the files of the project.

`--json` has `out`, `entry` (what to open), `files`, `bytes`, `left_out`, and `assets`: for each kind its `files`, its
`bytes`, and `before`, what they are in the project. Look there first when a game is too large.

## Updates

A game with `updates` looks for a newer version when it starts, and its settings have "Check for updates…". Web games are
always the newest.

1. `kuroko keys ~/keys/my-game`, once in the life of the game. It writes `my-game.secret` and `my-game.pub`. **The author
   runs this and keeps the secret file, with a copy in a safe place**: with it, anyone can change the game of every
   player; without it, nobody can update it. Never put it into the game's folder, a repository or a chat.
2. The public key and the place of the versions go into `kuroko.json`: a repository on GitHub, or the address of
   `latest.json` on a host of your own.

   ```json
   "version": "1.1.0",
   "updates": { "public_key": "…", "github": "owner/repository" }
   ```

   ```json
   "updates": { "public_key": "…", "url": "https://example.com/my-game/latest.json" }
   ```

3. Raise `version`, then make the release. Keep the folder: with the last three versions in it, players of those fetch
   only what changed.

   ```sh
   kuroko release --target windows,linux,web --key ~/keys/my-game.secret --notes news.md --out releases
   ```

4. The author uploads the files: to the GitHub release `v1.1.0`, or beside `latest.json`; `latest.json` and
   `latest.json.sig` last, as players hear of the version by them. `--base-url` names another place for the archives.

A game without `updates` can be released as well; then `--key` is left out, and it only gets its archives.

## Patches and extra content

A pack is a folder that players put into `packs/`, beside the game or in its data folder. It holds only what is new since
an export, is signed with the key of the game, and the player refuses one that is unsigned, changed, or made for another
game or version, and says so.

```sh
kuroko export --patch-from dist/1.0.0 --key ~/keys/my-game.secret --out patch-1.0.1
kuroko export --patch-from dist/1.0.0 --key ~/keys/my-game.secret --extra epilogue --title "The Epilogue" --out epilogue
```

- `updates.public_key` has to be in the game *before* it is first given to players, or none of its packs will load. The
  key alone is enough: packs need no `github` or `url`.
- A patch brings the game to the project's `version`. Extra content (`--extra`) leaves the version as it is, and fits
  every compatible one; `--fits ">=1.2.0, <2"` says it otherwise.
- `--patch-from` is an export of what players have, made with this version of Kuroko: keep each one you give away.
- Saves go on with a patch. Without some extra content the game plays as before; only a save made inside of it cannot be
  loaded until it is back.
- Freeze the ids (`kuroko freeze-ids`) before the first release: saves find their lines by them.
- An update of an installed game keeps packs: before it replaces the program and what is beside it, the game copies them
  to its data folder.
- Web games have no packs.
