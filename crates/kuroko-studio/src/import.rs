//! Taking pictures and sounds into a game.

use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use kuroko_project::AssetKind;

use crate::workspace::Workspace;

/// Copies the file `from` to where the key `key` of `kind` is looked for, and
/// returns its place in the game. A file that was there before goes to
/// `.cache/recovered`.
pub fn import(
    workspace: &Workspace,
    kind: AssetKind,
    key: &str,
    from: &Path,
) -> Result<String, String> {
    let extension = extension(from);
    if !kind.extensions().contains(&extension.as_str()) {
        let known = kind.extensions().join(", ");
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!("“{name}” has another format: {known} work here"));
    }
    // A key may name a whole path, as the cards of characters do.
    let stem = match key.starts_with("assets/") {
        true => key
            .rsplit_once('.')
            .map_or(key, |(stem, _)| stem)
            .to_owned(),
        false => format!("{}{key}", kind.directories()[0]),
    };
    let file = format!("{stem}.{extension}");
    let to = workspace.path(&file).map_err(|error| error.to_string())?;
    let error = |error: std::io::Error| format!("cannot take over “{}”: {error}", from.display());
    if fs::canonicalize(from).map_err(error)? == fs::canonicalize(&to).unwrap_or_default() {
        return Ok(file);
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(error)?;
    }
    // Another format of the same name could be the one that is found.
    for extension in kind.extensions() {
        let old = format!("{stem}.{extension}");
        let path = workspace.path(&old).map_err(|error| error.to_string())?;
        if path.is_file() {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            let now = now.unwrap_or_default().as_millis();
            let kept = workspace.cache().map_err(error)?.join("recovered");
            fs::create_dir_all(&kept).map_err(error)?;
            fs::rename(&path, kept.join(format!("{now}-{}", old.replace('/', "_"))))
                .map_err(error)?;
        }
    }
    fs::copy(from, &to).map_err(error)?;
    Ok(file)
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
    use crate::workspace::tests::Folder;

    #[test]
    fn files_go_where_their_key_is_looked_for() {
        let game = Folder::new("import");
        game.write("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#);
        game.write("assets/bg/hill.png", "old");
        let elsewhere = Folder::new("import-from");
        elsewhere.write("Rainy Street.WEBP", "new");
        elsewhere.write("song.ogg", "new");
        let mut workspace = Workspace::open(&game.0).expect("a game");
        let from = elsewhere.0.join("Rainy Street.WEBP");
        assert_eq!(key_of(&from), "rainy_street");
        let file = import(&workspace, AssetKind::Bg, "hill", &from).expect("imported");
        assert_eq!(file, "assets/bg/hill.webp");
        assert!(
            !game.0.join("assets/bg/hill.png").exists(),
            "it would be found first"
        );
        assert_eq!(
            fs::read_dir(game.0.join(".cache/recovered"))
                .expect("kept")
                .count(),
            1
        );
        let again = import(&workspace, AssetKind::Bg, "hill", &game.0.join(&file));
        assert_eq!(again.as_deref(), Ok("assets/bg/hill.webp"));
        assert_eq!(game.read(&file), "new");
        let sprite = "assets/chars/rin/smile.png";
        let file = import(&workspace, AssetKind::Sprite, sprite, &from).expect("imported");
        assert_eq!(file, "assets/chars/rin/smile.webp");
        assert!(
            import(
                &workspace,
                AssetKind::Bg,
                "x",
                &elsewhere.0.join("song.ogg")
            )
            .is_err()
        );
        assert!(import(&workspace, AssetKind::Bg, "../../x", &from).is_err());
        workspace.sync().expect("read");
        assert_eq!(
            workspace.project().asset(AssetKind::Bg, "hill"),
            Some("assets/bg/hill.webp")
        );
    }

    #[test]
    fn names_for_files() {
        assert_eq!(slug("  The Old  Pier! "), "the_old_pier");
        assert_eq!(slug("山の上"), "山の上");
        assert_eq!(slug("!?"), "");
    }
}
