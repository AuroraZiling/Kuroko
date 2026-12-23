//! The system's dialogs for folders and files, by path: NSH's own picker
//! hands TSX the bytes of a file and not where it is.

use std::path::PathBuf;

use kuroko_project::AssetKind;
use kuroko_tools::import;
use nsh_core::{
    file_dialog::{FileFilter, OpenDialog},
    prelude::*,
};

/// The system's dialogs that Studio opens.
#[module]
pub struct StudioDialogs;

#[module]
impl StudioDialogs {
    /// Asks for a folder, starting in `directory`; `null` when the user
    /// cancels.
    pub async fn folder(
        title: String,
        button: String,
        directory: Option<String>,
    ) -> Result<Option<String>, String> {
        let mut dialog = OpenDialog::folders().title(title).button_label(button);
        if let Some(directory) = directory.map(PathBuf::from).filter(|path| path.is_dir()) {
            dialog = dialog.directory(directory);
        }
        first(pick_paths(dialog).await?)
    }

    /// Asks for a file that can be an asset of `kind`; `null` when the user
    /// cancels.
    pub async fn asset(kind: String) -> Result<Option<String>, String> {
        let kind = AssetKind::named(&kind).ok_or_else(|| format!("no asset is a `{kind}`"))?;
        let known = kind.extensions().iter().copied();
        let dialog = OpenDialog::files()
            .title("Import a file")
            .button_label("Import")
            .filter(FileFilter::new(known_as(kind), known));
        first(pick_paths(dialog).await?)
    }

    /// Asks for a text that can be a page of the notes; `null` when the user
    /// cancels.
    pub async fn text() -> Result<Option<String>, String> {
        let dialog = OpenDialog::files()
            .title("Take in a text")
            .button_label("Take in")
            .filter(FileFilter::new("Texts", import::TEXTS));
        first(pick_paths(dialog).await?)
    }
}

fn first(paths: Option<Vec<PathBuf>>) -> Result<Option<String>, String> {
    let Some(path) = paths.into_iter().flatten().next() else {
        return Ok(None);
    };
    let path = path.into_os_string().into_string();
    path.map(Some)
        .map_err(|path| format!("“{}” has a name Studio cannot use", path.display()))
}

fn known_as(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Bg
        | AssetKind::Cg
        | AssetKind::Sprite
        | AssetKind::Prop
        | AssetKind::Mask
        | AssetKind::Ui => "Pictures",
        AssetKind::Font => "Fonts",
        AssetKind::Video => "Videos",
        _ => "Sounds",
    }
}
