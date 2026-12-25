# What stays when Kuroko changes

A visual novel takes years to write, and its readers keep their saves for as long. This is what every version of Kuroko
promises to both, from 0.1.0 on.

## Games

A game that `kuroko check` finds no error in opens in every later version, and plays the same: the same beats in the same
order, with the same choices, values and endings. That goes for everything in its folder that the documentation
describes: scenes, character cards, `kuroko.json`, `theme.json`, translations, and the screens in `ui/`.

- New directives, options and fields are added beside the old ones. A game that does not use them does not notice.
- What gets a new name keeps the old one as well.
- If a file format ever has to change, `schema_version` in `kuroko.json` goes up, and the new version still reads the
  old format.
- A new version can say more in `kuroko check`: warnings, not errors.

Two things can look different: a fault that was against the documentation gets mended, and pictures may be drawn more
finely. [CHANGELOG.md](CHANGELOG.md) lists the first kind under "Mended", with what to do about it.

## Saves

A save loads in every later version of Kuroko, and so do the settings, the gallery and everything else a reader has
reached.

- It also loads after the story was edited. With `kuroko freeze-ids` it finds its line wherever that went; without, the
  nearest one in its label.
- A patch and extra content leave saves alone. When extra content is taken away, a save made in it can no longer be
  loaded; all others can.
- It does not go the other way: an older version says that a save is newer, and leaves it as it is.

## Exported games

An exported game has its player in it. It does not need Kuroko, and a new version of Kuroko does not change it.

- A pack (`kuroko export --patch-from`) is made with the version of Kuroko that the game was exported with; the first two
  numbers have to be the same. For anything else, make a release.
- Installed games update from any version to any later one.

## Commands

The options, exit codes and JSON fields of `kuroko` and the tools of `kuroko-mcp` stay. JSON output can get more fields.
The text for people can change at any time.

## Not promised

The Rust crates and the TypeScript of the player are Kuroko's own: a game that uses more of them than `kuroko/ui`
describes may have to change with a new version.

## How it is kept

`crates/kuroko-runtime/tests/saves/` has games of every version with saves from all over them. The tests play each game
through and load each save, with every change. They also fail when this version writes other saves than the ones that are
kept for it: `cargo test -p kuroko-runtime --test runtime -- --ignored write_saves` writes those anew until the version is
released, and after that the version number goes up first. `cargo xtask dist` runs these tests before it makes a release.
