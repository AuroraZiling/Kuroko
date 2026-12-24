//! The system's dialogs for folders and files, by path: NSH's own picker
//! hands TSX the bytes of a file and not where it is.

use std::path::PathBuf;

use kuroko_project::AssetKind;
use kuroko_tools::import;
use nsh_core::{file_dialog::FileFilter, prelude::*};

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
        let mut dialog = file_dialog().title(title).button_label(button);
        if let Some(directory) = directory.map(PathBuf::from).filter(|path| path.is_dir()) {
            dialog = dialog.directory(directory);
        }
        named(dialog.open_folder().await?)
    }

    /// Asks for a file that can be an asset of `kind`, which are `called` so in
    /// the dialog; `null` when the user cancels.
    pub async fn asset(
        kind: String,
        title: String,
        button: String,
        called: String,
    ) -> Result<Option<String>, String> {
        let kind = AssetKind::named(&kind).ok_or_else(|| format!("no asset is a `{kind}`"))?;
        let known = kind.extensions().iter().copied();
        let dialog = file_dialog().title(title).button_label(button);
        let dialog = dialog.filter(FileFilter::new(called, known));
        named(dialog.open_file().await?)
    }

    /// Asks for a file with one of these extensions; `null` when the user
    /// cancels.
    pub async fn open(
        title: String,
        button: String,
        called: String,
        extensions: Vec<String>,
    ) -> Result<Option<String>, String> {
        let dialog = file_dialog().title(title).button_label(button);
        let dialog = dialog.filter(FileFilter::new(called, extensions));
        named(dialog.open_file().await?)
    }

    /// Asks where to write the file `name`; `null` when the user cancels.
    pub async fn save(title: String, name: String) -> Result<Option<String>, String> {
        let extension = name.rsplit('.').next().unwrap_or_default().to_owned();
        let dialog = file_dialog()
            .title(title)
            .file_name(name)
            .filter(FileFilter::new(extension.to_uppercase(), [extension]));
        named(dialog.save_file().await?)
    }

    /// Asks for a text that can be a page of the notes; `null` when the user
    /// cancels.
    pub async fn text(
        title: String,
        button: String,
        called: String,
    ) -> Result<Option<String>, String> {
        let known = import::TEXTS.iter().map(|&known| known.to_owned());
        Self::open(title, button, called, known.collect()).await
    }
}

fn named(path: Option<PathBuf>) -> Result<Option<String>, String> {
    let Some(path) = path else {
        return Ok(None);
    };
    let path = path.into_os_string().into_string();
    path.map(Some)
        .map_err(|path| format!("“{}” has a name Studio cannot use", path.display()))
}
