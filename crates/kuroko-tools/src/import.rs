//! Taking pictures and sounds into a game.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, anyhow, bail};
use kuroko_project::{AssetKind, Project};
use serde_json::Value;

use crate::{cache, change, files};

/// Copies the file `from` to where the key `key` of `kind` is looked for in
/// the game at `root`, and returns its place in the game. A file that was
/// there before goes to `.cache/recovered`.
pub fn import(root: &Path, kind: AssetKind, key: &str, from: &Path) -> anyhow::Result<String> {
    let extension = extension(from);
    if !kind.extensions().contains(&extension.as_str()) {
        let known = kind.extensions().join(", ");
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        bail!("“{name}” has another format: {known} work here");
    }
    // A key may name a whole path, as the cards of characters do.
    let expected = Project::expected_path(kind, key);
    let stem = expected
        .rsplit_once('.')
        .map_or(&*expected, |(stem, _)| stem);
    let place = |file: &str| {
        files::inside(root, file).ok_or_else(|| anyhow!("`{file}` is not a file of the game"))
    };
    let file = format!("{stem}.{extension}");
    let to = place(&file)?;
    let trouble = || format!("cannot take over “{}”", from.display());
    let real = fs::canonicalize(from).with_context(trouble)?;
    if real == fs::canonicalize(&to).unwrap_or_default() {
        return Ok(file);
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).with_context(trouble)?;
    }
    // Another format of the same name could be the one that is found.
    retire(root, kind, stem).with_context(trouble)?;
    fs::copy(from, &to).with_context(trouble)?;
    Ok(file)
}

/// Takes the file with the key `key` of `kind` out of the game at `root`.
/// Where it is kept, for whoever wants it back; `None` when there was none.
pub fn take_away(root: &Path, kind: AssetKind, key: &str) -> anyhow::Result<Option<PathBuf>> {
    let expected = Project::expected_path(kind, key);
    let stem = (expected.rsplit_once('.')).map_or(&*expected, |(stem, _)| stem);
    retire(root, kind, stem).with_context(|| format!("cannot take “{key}” away"))
}

/// Moves the files `stem` of every format of `kind` to `.cache/recovered`.
/// The place of the one that was found first.
fn retire(root: &Path, kind: AssetKind, stem: &str) -> anyhow::Result<Option<PathBuf>> {
    let mut first = None;
    for extension in kind.extensions() {
        let file = format!("{stem}.{extension}");
        let path = files::inside(root, &file)
            .ok_or_else(|| anyhow!("`{file}` is not a file of the game"))?;
        if path.is_file() {
            let kept = cache::recovered(root, &file)?;
            fs::rename(&path, &kept)?;
            first.get_or_insert(kept);
        }
    }
    Ok(first)
}

/// Makes `from` the asset `key` of `kind` in the game at `root`, and returns
/// the files of the game that changed. The key of a sprite is
/// `character/expression`, and the character's card gets the picture too.
pub fn register(
    root: &Path,
    project: &Project,
    kind: AssetKind,
    key: &str,
    from: &Path,
) -> anyhow::Result<Vec<String>> {
    if kind != AssetKind::Sprite || key.starts_with("assets/") {
        return Ok(vec![import(root, kind, key, from)?]);
    }
    let Some((id, expression)) = key.split_once('/') else {
        bail!("the key of a sprite is `character/expression`, such as `rin/smile`, not `{key}`");
    };
    let Some(character) = project.cast.get(id) else {
        bail!("the game has no character `{id}`");
    };
    let paths = character
        .expressions
        .get(expression)
        .map(|known| known.paths());
    if paths
        .unwrap_or_default()
        .iter()
        .any(|path| path.contains('{'))
    {
        let dresses = character.dresses();
        let sprites: Vec<_> = dresses
            .filter_map(|dress| project.sprite(id, expression, dress))
            .collect();
        let missing = sprites.iter().flat_map(|sprite| &sprite.missing);
        let there = sprites.iter().flat_map(|sprite| &sprite.layers);
        let file = missing.chain(there).next().map_or("", String::as_str);
        bail!("`{key}` has a picture for each outfit or pose: name the file, such as `{file}`");
    }
    let card = format!("characters/{id}.yaml");
    let path = files::inside(root, &card).context("the card is not a file of the game")?;
    let text = fs::read_to_string(&path).with_context(|| format!("cannot read `{card}`"))?;
    let picture = import(root, kind, key, from)?;
    let value = Value::from(picture.as_str());
    // Lines are edited without the marks of Windows, and get them back.
    let edited = change::character(
        &text.replace("\r\n", "\n"),
        &["expressions", expression],
        Some(&value),
    );
    let edited = edited.map_err(|error| anyhow!("{card}: {error}"))?;
    let edited = match text.contains("\r\n") {
        true => edited.replace('\n', "\r\n"),
        false => edited,
    };
    files::write_changed(&path, edited)?;
    Ok(vec![picture, card])
}

/// What the files of texts end with.
pub const TEXTS: [&str; 3] = ["md", "markdown", "txt"];

/// The text of a file that becomes a page of the lorebook, with the line
/// endings Studio writes.
pub fn text(from: &Path) -> anyhow::Result<String> {
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    if !TEXTS.contains(&extension(from).as_str()) {
        bail!(
            "“{name}” has another format: {} work here",
            TEXTS.join(", ")
        );
    }
    let text = fs::read_to_string(from).with_context(|| format!("cannot read “{name}”"))?;
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    Ok(format!("{}\n", text.trim_end()))
}

fn extension(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().to_lowercase()
}

/// A key after a file's name: `Rainy Street.png` is `rainy_street`.
pub fn key_of(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    slug(&name)
}

/// A name for files and scripts out of free text. Letters of every language
/// stay.
pub fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.trim().chars() {
        match c {
            c if c.is_alphanumeric() || c == '-' => slug.extend(c.to_lowercase()),
            _ if !slug.is_empty() && !slug.ends_with('_') => slug.push('_'),
            _ => {}
        }
    }
    slug.trim_end_matches('_').to_owned()
}

/// What the files of this format may be, by a sound or picture dropped where
/// `wanted` are kept.
pub fn accepts(wanted: AssetKind, path: &Path) -> bool {
    wanted.extensions().contains(&extension(path).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str =
        r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#;

    fn write(root: &Path, file: &str, text: &str) {
        files::write(&root.join(file), text).expect("written");
    }

    fn read(root: &Path, file: &str) -> String {
        fs::read_to_string(root.join(file)).expect("a file")
    }

    #[test]
    fn files_go_where_their_key_is_looked_for() {
        let game = tempfile::tempdir().expect("a folder");
        let game = game.path();
        write(game, "assets/bg/hill.png", "old");
        let elsewhere = tempfile::tempdir().expect("a folder");
        write(elsewhere.path(), "Rainy Street.WEBP", "new");
        write(elsewhere.path(), "song.ogg", "new");
        let from = elsewhere.path().join("Rainy Street.WEBP");
        assert_eq!(key_of(&from), "rainy_street");
        let file = import(game, AssetKind::Bg, "hill", &from).expect("imported");
        assert_eq!(file, "assets/bg/hill.webp");
        assert!(
            !game.join("assets/bg/hill.png").exists(),
            "it would be found first"
        );
        let kept = fs::read_dir(game.join(".cache/recovered")).expect("kept");
        assert_eq!(kept.count(), 1);
        let again = import(game, AssetKind::Bg, "hill", &game.join(&file));
        assert_eq!(again.expect("the same file"), "assets/bg/hill.webp");
        assert_eq!(read(game, &file), "new");
        let kept = take_away(game, AssetKind::Bg, "hill").expect("taken away");
        assert!(!game.join(&file).exists());
        let kept = kept.expect("it was there");
        assert_eq!(fs::read_to_string(&kept).expect("kept"), "new");
        let back = import(game, AssetKind::Bg, "hill", &kept);
        assert_eq!(back.expect("put back"), "assets/bg/hill.webp");
        assert_eq!(
            take_away(game, AssetKind::Bg, "sea").expect("nothing to do"),
            None
        );
        let sprite = "assets/chars/rin/smile.png";
        let file = import(game, AssetKind::Sprite, sprite, &from).expect("imported");
        assert_eq!(file, "assets/chars/rin/smile.webp");
        let song = elsewhere.path().join("song.ogg");
        assert!(import(game, AssetKind::Bg, "x", &song).is_err());
        assert!(import(game, AssetKind::Bg, "../../x", &from).is_err());
    }

    #[test]
    fn a_sprite_gets_into_its_card() {
        let game = tempfile::tempdir().expect("a folder");
        let game = game.path();
        write(game, "kuroko.json", MANIFEST);
        write(game, "scenes/a.scene.md", "## start\n\n@ending x\n");
        let card = "id: rin\r\nname: Rin # short\r\nexpressions:\r\n  smile:\r\n    placeholder: \"x\"\r\n";
        write(game, "characters/rin.yaml", card);
        write(game, "new.png", "a picture");
        let from = game.join("new.png");
        let project = crate::Game::open(game).expect("a game").loaded.project;
        let register = |key: &str| register(game, &project, AssetKind::Sprite, key, &from);
        let changed = register("rin/smile").expect("registered");
        assert_eq!(
            changed,
            ["assets/chars/rin/smile.png", "characters/rin.yaml"]
        );
        assert_eq!(
            read(game, "characters/rin.yaml"),
            "id: rin\r\nname: Rin # short\r\nexpressions:\r\n  smile: \"assets/chars/rin/smile.png\"\r\n"
        );
        assert!(register("haru/smile").is_err());
        assert!(register("smile").is_err());
    }

    #[test]
    fn a_sprite_with_outfits_is_registered_by_its_file() {
        let game = tempfile::tempdir().expect("a folder");
        let game = game.path();
        write(game, "kuroko.json", MANIFEST);
        write(game, "scenes/a.scene.md", "## start\n@ending done\n");
        let card = "id: rin\nname: Rin\noutfits: [casual, uniform]\nexpressions:\n  smile: assets/chars/rin/{outfit}/smile.png\n";
        write(game, "characters/rin.yaml", card);
        write(game, "assets/chars/rin/casual/smile.png", "a picture");
        write(game, "new.png", "a picture");
        let from = game.join("new.png");
        let project = crate::Game::open(game).expect("a game").loaded.project;
        let register = |key: &str| register(game, &project, AssetKind::Sprite, key, &from);
        let refused = register("rin/smile").expect_err("there are two of them");
        let file = "assets/chars/rin/uniform/smile.png";
        assert!(refused.to_string().contains(file), "{refused}");
        assert_eq!(register(file).expect("registered"), [file]);
        assert_eq!(read(game, "characters/rin.yaml"), card);
    }

    #[test]
    fn a_text_becomes_a_page() {
        let folder = tempfile::tempdir().expect("a folder");
        let folder = folder.path();
        write(
            folder,
            "The Hill.TXT",
            "\u{feff}# The hill\r\n\r\nIt is high.\r\n\r\n",
        );
        write(folder, "hill.png", "a picture");
        let page = text(&folder.join("The Hill.TXT")).expect("a text");
        assert_eq!(page, "# The hill\n\nIt is high.\n");
        assert!(text(&folder.join("hill.png")).is_err());
        assert!(text(&folder.join("gone.md")).is_err());
    }

    #[test]
    fn names_for_files() {
        assert_eq!(slug("  The Old  Pier! "), "the_old_pier");
        assert_eq!(slug("山の上"), "山の上");
        assert_eq!(slug("!?"), "");
    }
}
