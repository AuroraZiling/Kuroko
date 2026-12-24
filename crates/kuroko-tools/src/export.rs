//! `kuroko export`: a prebuilt player, the game's bundle and assets, and its
//! compiled screens, put together into one folder.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use kuroko_files::BUNDLE;
use kuroko_project::{Manifest, ProjectBundle};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::assets::{Assets, KindSize};
use crate::files;
use crate::icon::{self, Icon};
use crate::player::{self, Target};
use crate::ui::UiProject;
use crate::{Finding, Game, Progress};

/// Marks a folder that an export may replace.
pub(crate) const MARKER: &str = "kuroko-export.json";
/// Where an export is put together, inside its folder: then it takes its place by
/// renaming alone, and no other folder has to be writable.
const WORK: &str = ".kuroko-export";
/// The folder of the game's data, next to the page or the program.
const GAME: &str = "game";

/// What [`MARKER`] says: enough to tell later what players have.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Marker {
    game: String,
    version: String,
    target: Target,
    /// The version of Kuroko, whose player it is.
    pub(crate) kuroko: String,
    /// Where the game's data is.
    data: String,
    /// The digest of the game's own screens, which are a part of the program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ui: Option<String>,
}

impl Marker {
    /// Reads that of the export in `folder`.
    pub(crate) fn read(folder: &Path) -> anyhow::Result<Self> {
        let text = fs::read_to_string(folder.join(MARKER))
            .with_context(|| format!("`{}` is no export of a game", folder.display()))?;
        serde_json::from_str(&text).with_context(|| {
            let folder = folder.display();
            format!("`{folder}` is an export of another version of Kuroko")
        })
    }

    /// The folder of the game's data in the export in `folder`.
    pub(crate) fn data(&self, folder: &Path) -> anyhow::Result<PathBuf> {
        files::inside(folder, &self.data)
            .with_context(|| format!("`{}` has no game", folder.display()))
    }
}

/// What an export made.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Whether the game was exported.
    pub ok: bool,
    /// Where it runs.
    pub target: Target,
    /// The folder.
    pub out: String,
    /// What a player opens in it.
    pub entry: String,
    /// How many files it has.
    pub files: usize,
    /// Their size.
    pub bytes: u64,
    /// What the game's assets weigh, kind by kind.
    pub assets: Vec<KindSize>,
    /// The assets that stayed behind, because nothing uses them.
    pub left_out: Vec<String>,
    /// The errors that kept it from being exported.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Finding>,
}

/// Exports the game in `dir` to the folder `out`, unless it has errors.
pub fn run(
    progress: Progress<'_>,
    dir: &Path,
    target: Target,
    out: &Path,
) -> anyhow::Result<Report> {
    let (ready, errors) = Ready::new(dir)?;
    if !errors.is_empty() {
        return Ok(Report {
            ok: false,
            target,
            out: files::slashes(out),
            entry: String::new(),
            files: 0,
            bytes: 0,
            assets: Vec::new(),
            left_out: Vec::new(),
            diagnostics: errors,
        });
    }
    let draft = Draft::new(out, MARKER)?;
    let player = player::find(progress, target)?;
    let assets = Assets::gather(progress, &ready.game, dir, &draft.pictures())?;
    ready.export(progress, &player, &assets, target, draft)
}

/// A game without errors.
pub(crate) struct Ready<'a> {
    pub(crate) game: Game,
    dir: &'a Path,
    ui: Option<UiProject>,
}

impl<'a> Ready<'a> {
    /// The game in `dir`, and what keeps it from being exported.
    pub(crate) fn new(dir: &'a Path) -> anyhow::Result<(Self, Vec<Finding>)> {
        let game = Game::open(dir)?;
        let mut errors = game.errors();
        let ui = UiProject::prepare(&game, dir)?;
        if let Some(ui) = &ui {
            let (found, _) = ui.check()?;
            errors.extend(found.into_iter().filter(Finding::is_error));
        }
        Ok((Self { game, dir, ui }, errors))
    }

    /// Puts it together with its `assets` and a `player`, and where the
    /// `draft` is for.
    pub(crate) fn export(
        &self,
        progress: Progress<'_>,
        player: &Path,
        assets: &Assets,
        target: Target,
        draft: Draft<'_>,
    ) -> anyhow::Result<Report> {
        progress("Assembling the game");
        let manifest = &self.game.project().manifest;
        let icon = icon::of(self.game.project(), self.dir);
        let icon = icon.map(|path| Icon::read(&path)).transpose()?;
        let (out, made) = (draft.out, draft.made());
        let app = App {
            manifest,
            player,
            out: &made,
            icon,
        };
        let (entry, data) = app.assemble(target, self.ui.as_ref())?;
        let marker = Marker {
            game: manifest.id.clone(),
            version: manifest.version.clone(),
            target,
            kuroko: env!("CARGO_PKG_VERSION").to_owned(),
            data: files::slashes(data.strip_prefix(&made)?),
            ui: crate::ui::digest(self.dir)?,
        };
        let marker = serde_json::to_string_pretty(&marker)?;
        files::write(&made.join(MARKER), format!("{marker}\n"))?;
        let mut bundle = ProjectBundle::new(&self.game.source)?;
        bundle.assets.retain(|file| !assets.left_out.contains(file));
        bundle.stored.clone_from(&assets.stored);
        files::write(&data.join(BUNDLE), serde_json::to_string(&bundle)?)?;
        // A page fetches files one by one.
        let packed = manifest.export.pack && target != Target::Web;
        assets.write(&data, packed)?;
        draft.finish()?;

        let mut report = Report {
            ok: true,
            target,
            out: files::slashes(out),
            entry: files::slashes(&entry),
            files: 0,
            bytes: 0,
            assets: assets.sizes(),
            left_out: assets.left_out.clone(),
            diagnostics: Vec::new(),
        };
        for file in files::list(out)? {
            report.files += 1;
            report.bytes += fs::metadata(out.join(file))?.len();
        }
        Ok(report)
    }
}

/// Puts the program of a game into `out`, without the game itself; where the
/// program is in there.
pub(crate) fn program(
    manifest: &Manifest,
    player: &Path,
    out: &Path,
    target: Target,
    ui: Option<&UiProject>,
) -> anyhow::Result<PathBuf> {
    let app = App {
        manifest,
        player,
        out,
        icon: None,
    };
    Ok(app.assemble(target, ui)?.0)
}

/// An export in the making. The earlier one stays as it is until this one is
/// done, and for good when it fails.
pub(crate) struct Draft<'a> {
    out: &'a Path,
    /// The file that says what the folder is.
    marker: &'static str,
    /// Whether the folder is only there for this one.
    fresh: bool,
}

impl<'a> Draft<'a> {
    /// Begins one for the folder `out`, which must be empty or an earlier
    /// export: one with the file `marker`.
    pub(crate) fn new(out: &'a Path, marker: &'static str) -> anyhow::Result<Self> {
        let fresh = !out.exists();
        if !fresh && !entries(out)?.is_empty() && !out.join(marker).is_file() {
            anyhow::bail!(
                "`{}` is not empty, and not an earlier export",
                out.display()
            );
        }
        let draft = Self { out, marker, fresh };
        // One that was cut off leaves its files.
        draft.clean()?;
        let made = draft.made();
        fs::create_dir_all(&made)
            .with_context(|| format!("cannot make the folder `{}`", made.display()))?;
        Ok(draft)
    }

    /// Where to put it together.
    pub(crate) fn made(&self) -> PathBuf {
        self.out.join(WORK).join("new")
    }

    /// Where pictures wait to go along.
    pub(crate) fn pictures(&self) -> PathBuf {
        self.out.join(WORK).join("pictures")
    }

    /// Puts it in the place of the earlier one.
    pub(crate) fn finish(self) -> anyhow::Result<()> {
        let (made, old) = (self.made(), self.out.join(WORK).join("old"));
        fs::create_dir_all(&old)
            .with_context(|| format!("cannot make the folder `{}`", old.display()))?;
        let mut leaving = entries(self.out)?;
        let mut coming = entries(&made)?;
        // The folder is without the marker for no longer than it takes to
        // rename a file: an export that is cut off can be replaced.
        leaving.sort_by_key(|name| name == self.marker);
        coming.sort_by_key(|name| name != self.marker);
        let leaving = leaving
            .iter()
            .map(|name| (self.out.join(name), old.join(name)));
        let coming = coming
            .iter()
            .map(|name| (made.join(name), self.out.join(name)));
        let moves: Vec<_> = leaving.chain(coming).collect();
        for (done, (from, to)) in moves.iter().enumerate() {
            let Err(error) = files::rename(from, to) else {
                continue;
            };
            let failure = anyhow::Error::new(error).context(format!(
                "cannot replace `{}`; is a file in it open?",
                self.out.display()
            ));
            let back = |(from, to): &(PathBuf, PathBuf)| files::rename(to, from);
            if moves[..done].iter().rev().try_for_each(back).is_err() {
                let kept = old.display().to_string();
                // Nothing may remove what could not be put back.
                std::mem::forget(self);
                return Err(failure.context(format!("the earlier export is in `{kept}` now")));
            }
            return Err(failure);
        }
        self.clean()
            .context("the game was exported, but the earlier export is still there; is it open?")
    }

    fn clean(&self) -> anyhow::Result<()> {
        let work = self.out.join(WORK);
        if !work.exists() {
            return Ok(());
        }
        fs::remove_dir_all(&work).with_context(|| format!("cannot remove `{}`", work.display()))
    }
}

impl Drop for Draft<'_> {
    fn drop(&mut self) {
        let _ = self.clean();
        if self.fresh {
            // Only an empty folder goes.
            let _ = fs::remove_dir(self.out);
        }
    }
}

/// What is in `folder`, but for the export in the making.
fn entries(folder: &Path) -> anyhow::Result<Vec<OsString>> {
    let names = || -> std::io::Result<Vec<_>> {
        let names = fs::read_dir(folder)?.map(|entry| Ok(entry?.file_name()));
        names
            .filter(|name| !matches!(name, Ok(name) if name == WORK))
            .collect()
    };
    names().with_context(|| format!("cannot read `{}`", folder.display()))
}

/// What browsers install a page by.
const WEB_MANIFEST: &str = "manifest.webmanifest";

/// Where an app's updates come from, and whose extensions it runs. NSH takes
/// the id that extensions are signed for from here, not from `app.json`.
const UPDATER: &str = "nsh-updater.json";

struct App<'a> {
    manifest: &'a Manifest,
    player: &'a Path,
    out: &'a Path,
    icon: Option<Icon>,
}

/// What to open, and the folder for the game's data.
type Assembled = (PathBuf, PathBuf);

impl App<'_> {
    fn assemble(&self, target: Target, ui: Option<&UiProject>) -> anyhow::Result<Assembled> {
        match target {
            Target::Web => self.web(ui),
            Target::Windows => self.program(".exe", ui),
            Target::Linux => self.program("", ui),
            Target::Macos => self.bundle(ui),
        }
    }

    fn web(&self, ui: Option<&UiProject>) -> anyhow::Result<Assembled> {
        files::copy_all(self.player, self.out)?;
        let data = self.out.join(GAME);
        let imported = ui.map_or_else(|| Ok(Vec::new()), |ui| ui.bundle(&data))?;
        let index = self.out.join("index.html");
        let page = fs::read_to_string(&index).context("the web player has no index.html")?;
        let page = with_files(&titled(&page, &self.manifest.title), &imported)?;
        let icon = self.icon.as_ref();
        let icons = icon.map(|icon| icon.write_web(self.out)).transpose()?;
        let page = match &icons {
            Some([(_, tab), (_, home), ..]) => with_icons(&page, tab, home),
            None => page,
        };
        files::write(&index, page)?;
        let install = self.out.join(WEB_MANIFEST);
        if install.is_file() {
            let Manifest { id, title, .. } = self.manifest;
            edit_json(&install, |app| {
                app["id"] = json!(id);
                app["name"] = json!(title);
                app["short_name"] = json!(title);
                if let Some([_, _, installed @ ..]) = &icons {
                    let icon = |(side, path): &(u32, String)| {
                        let sizes = format!("{side}x{side}");
                        json!({ "src": path, "sizes": sizes, "type": "image/png" })
                    };
                    app["icons"] = installed.iter().map(icon).collect();
                }
            })?;
        }
        // The player's compressed copies of these say what they said before.
        for name in ["index.html", WEB_MANIFEST] {
            for compressed in ["br", "gz"] {
                let copy = self.out.join(format!("{name}.{compressed}"));
                if copy.is_file() {
                    fs::remove_file(&copy)
                        .with_context(|| format!("cannot remove `{}`", copy.display()))?;
                }
            }
        }
        Ok((PathBuf::from("index.html"), data))
    }

    /// A folder with a program, as for Windows and Linux.
    fn program(&self, extension: &str, ui: Option<&UiProject>) -> anyhow::Result<Assembled> {
        files::copy_all(self.player, self.out)?;
        let name = format!("{}{extension}", file_name(&self.manifest.title));
        let program = self.program_in(self.out, extension)?;
        let nsh = self.out.join("nsh");
        if extension.is_empty() {
            self.desktop_entry(&name)?;
        } else if let Some(icon) = &self.icon {
            icon.write_windows(&nsh.join("icon.ico"), &program)?;
        }
        fs::rename(&program, self.out.join(&name))?;
        self.resources(&nsh, ui)?;
        Ok((PathBuf::from(name), self.out.join(GAME)))
    }

    /// How a Linux desktop lists the game: by its id, which its windows have too.
    fn desktop_entry(&self, program: &str) -> anyhow::Result<()> {
        let Manifest { id, title, .. } = self.manifest;
        if let Some(icon) = &self.icon {
            icon.write_png(&self.out.join(format!("{id}.png")), 512)?;
        }
        for file in files::list(self.out)? {
            if file
                .extension()
                .is_none_or(|extension| extension != "desktop")
            {
                continue;
            }
            let entry = self.out.join(file);
            let player = fs::read_to_string(&entry)
                .with_context(|| format!("cannot read `{}`", entry.display()))?;
            let kept = player.lines().filter(|line| {
                let key = line.split(['=', '[']).next().unwrap_or_default();
                !matches!(key, "Name" | "Exec" | "Icon" | "StartupWMClass")
            });
            let mut text: String = kept.flat_map(|line| [line, "\n"]).collect();
            let quoted = |text: &str, special: &[char]| -> String {
                let escape = |c| special.contains(&c).then_some('\\');
                text.chars()
                    .flat_map(|c| escape(c).into_iter().chain([c]))
                    .collect()
            };
            // The value of a key is read once, and a quoted program again.
            let program = quoted(program, &['"', '`', '$', '\\']);
            text.push_str(&format!(
                "Name={}\nExec=\"{}\"\nStartupWMClass={id}\n",
                quoted(title, &['\\']),
                quoted(&program, &['\\']),
            ));
            if self.icon.is_some() {
                text.push_str(&format!("Icon={id}\n"));
            }
            fs::remove_file(&entry)
                .with_context(|| format!("cannot remove `{}`", entry.display()))?;
            files::write(&self.out.join(format!("{id}.desktop")), text)?;
        }
        Ok(())
    }

    /// An app of macOS. Its signature ends with its first change, so it has
    /// to be signed again, on a Mac.
    fn bundle(&self, ui: Option<&UiProject>) -> anyhow::Result<Assembled> {
        let name = format!("{}.app", file_name(&self.manifest.title));
        let app = self.out.join(&name);
        files::copy_all(self.player, &app)?;
        let resources = app.join("Contents/Resources");
        let info = app.join("Contents/Info.plist");
        let plist = fs::read_to_string(&info).context("the macOS player has no Info.plist")?;
        let Manifest {
            id, title, version, ..
        } = self.manifest;
        let plist = [
            ("CFBundleName", title),
            ("CFBundleDisplayName", title),
            ("CFBundleIdentifier", id),
            ("CFBundleShortVersionString", version),
        ]
        .iter()
        .fold(plist, |plist, (key, value)| {
            with_plist_string(&plist, key, value)
        });
        let plist = match &self.icon {
            Some(icon) => {
                icon.write_icns(&resources.join("AppIcon.icns"))?;
                with_plist_icon(&plist, "AppIcon")
            }
            None => plist,
        };
        files::write(&info, plist)?;
        self.resources(&resources.join("nsh"), ui)?;
        Ok((PathBuf::from(name), resources.join(GAME)))
    }

    /// The player's one program in `folder`.
    fn program_in(&self, folder: &Path, extension: &str) -> anyhow::Result<PathBuf> {
        let text = fs::read_to_string(self.player.join("nsh/app.json"))
            .context("the player has no nsh/app.json")?;
        let app: Value = serde_json::from_str(&text)?;
        let name = app["name"].as_str().context("nsh/app.json has no name")?;
        // On Linux the program's name has no capitals and no spaces.
        let plain = name.to_lowercase().replace(' ', "-");
        [name, &plain]
            .iter()
            .map(|name| folder.join(format!("{name}{extension}")))
            .find(|path| path.is_file())
            .with_context(|| format!("the player has no program `{name}{extension}`"))
    }

    /// Who the app is, and its screens as a package it trusts.
    fn resources(&self, nsh: &Path, ui: Option<&UiProject>) -> anyhow::Result<()> {
        edit_json(&nsh.join("app.json"), |app| self.name(app))?;
        // The player as built trusts a key nobody can sign for: `nsh package`
        // wants one, and `y = 2` is no point of the curve. The game's own
        // screens bring theirs; a game without any runs no extensions.
        let assets = nsh.join("assets");
        let updater = assets.join(UPDATER);
        let updates = &self.manifest.updates;
        if ui.is_none() && !updates.has_source() {
            return match updater.is_file() {
                true => fs::remove_file(&updater)
                    .with_context(|| format!("cannot remove `{}`", updater.display())),
                false => Ok(()),
            };
        }
        let package = assets.join("extensions/ui.nshpkg");
        let root = ui.map(|ui| ui.package(&self.manifest.id, &package));
        let root = root.transpose()?;
        if !updater.is_file() {
            files::write(&updater, "{}")?;
        }
        edit_json(&updater, |config| {
            self.name(config);
            match root {
                Some(root) => {
                    config["extensions"]["api"] = json!("1.0");
                    config["extensions"]["roots"] = json!([root]);
                }
                None => _ = config.as_object_mut().map(|keys| keys.remove("extensions")),
            }
            // Where its own newer versions are.
            if updates.has_source() {
                config["publicKey"] = json!(updates.public_key);
                match &updates.github {
                    Some(github) => config["github"] = json!(github),
                    None => config["url"] = json!(updates.url),
                }
            }
        })
    }

    /// Makes the app of `config` the game.
    fn name(&self, config: &mut Value) {
        config["name"] = json!(self.manifest.title);
        config["id"] = json!(self.manifest.id);
        config["version"] = json!(self.manifest.version);
    }
}

fn edit_json(path: &Path, edit: impl FnOnce(&mut Value)) -> anyhow::Result<()> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("the player has no `{}`", path.display()))?;
    let mut value =
        serde_json::from_str(&text).with_context(|| format!("`{}` is not JSON", path.display()))?;
    edit(&mut value);
    files::write(path, serde_json::to_string(&value)?)
}

/// `page` with the game's title.
fn titled(page: &str, title: &str) -> String {
    let (Some(start), Some(end)) = (page.find("<title>"), page.find("</title>")) else {
        return page.to_owned();
    };
    format!("{}<title>{}{}", &page[..start], escape(title), &page[end..])
}

/// `page` with the icon of its tab, and the one for a home screen.
fn with_icons(page: &str, tab: &str, home: &str) -> String {
    let links = format!(
        "<link rel=\"icon\" type=\"image/png\" sizes=\"32x32\" href=\"{tab}\">\n\
         <link rel=\"apple-touch-icon\" href=\"{home}\">"
    );
    page.replacen("</title>", &format!("</title>\n{links}"), 1)
}

/// `page` with what the game's own screens import, by its path in [`GAME`].
///
/// A page of NSH lists the files of its app by the paths its code knows them
/// by, and the fonts among them, which it loads before the app starts: code
/// that asks for a font has to find it there.
fn with_files(page: &str, imported: &[String]) -> anyhow::Result<String> {
    const LIST: &str = r#"id="nsh-app">"#;

    if imported.is_empty() {
        return Ok(page.to_owned());
    }
    let edit = || {
        let start = page.find(LIST)? + LIST.len();
        let end = start + page[start..].find("</script>")?;
        let mut app: Value = serde_json::from_str(&page[start..end]).ok()?;
        for path in imported {
            let url = format!("{GAME}/{}", url_path(path));
            app.get_mut("assets")?
                .as_object_mut()?
                .insert(path.clone(), url.into());
            if is_font(path) {
                app.get_mut("fonts")?
                    .as_array_mut()?
                    .push(path.as_str().into());
            }
        }
        // Nothing in there may end the script it is in.
        let app = app.to_string().replace('<', r"\u003c");
        Some(format!("{}{app}{}", &page[..start], &page[end..]))
    };
    edit().context("the web player's index.html has no list of its files")
}

/// Whether NSH takes the file at `path` for a font.
fn is_font(path: &str) -> bool {
    let extension = path.rsplit_once('.').map(|(_, extension)| extension);
    extension.is_some_and(|extension| {
        ["ttf", "otf", "ttc", "woff", "woff2"]
            .iter()
            .any(|font| extension.eq_ignore_ascii_case(font))
    })
}

/// `path` as a part of an address.
fn url_path(path: &str) -> String {
    let mut url = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/@".contains(&byte) {
            url.push(byte.into());
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

/// `plist` with another value for `key`, where it has the key.
fn with_plist_string(plist: &str, key: &str, value: &str) -> String {
    let edit = || {
        let at = plist.find(&format!("<key>{key}</key>"))?;
        let start = at + plist[at..].find("<string>")? + "<string>".len();
        let end = start + plist[start..].find("</string>")?;
        Some(format!(
            "{}{}{}",
            &plist[..start],
            escape(value),
            &plist[end..]
        ))
    };
    edit().unwrap_or_else(|| plist.to_owned())
}

/// `plist` with an icon file, which an app without one does not name.
fn with_plist_icon(plist: &str, name: &str) -> String {
    const KEY: &str = "CFBundleIconFile";

    if plist.contains(&format!("<key>{KEY}</key>")) {
        return with_plist_string(plist, KEY, name);
    }
    let Some(end) = plist.rfind("</dict>") else {
        return plist.to_owned();
    };
    let (before, after) = plist.split_at(end);
    format!("{before}<key>{KEY}</key>\n<string>{name}</string>\n{after}")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `title` as a file name on every system.
pub(crate) fn file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() {
        "Game".to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_become_file_names() {
        assert_eq!(file_name("Who? Me: a/b story..."), "Who Me a b story");
        assert_eq!(file_name("放課後"), "放課後");
        assert_eq!(file_name("???"), "Game");
    }

    #[test]
    fn a_page_gets_the_title() {
        let page = "<head><title>Player</title></head>";
        assert_eq!(
            titled(page, "A < B"),
            "<head><title>A &lt; B</title></head>"
        );
    }

    #[test]
    fn a_page_lists_what_the_screens_import() {
        let page = r#"<script type="application/json" id="nsh-app">{"id":"player","assets":{"own.png":"own.1.png"},"fonts":[]}</script><p>"#;
        let imported = ["ui/丘 1.png", "ui/Brand.TTF"].map(str::to_owned);
        let listed = with_files(page, &imported).expect("a page");
        let (_, rest) = listed.split_once("nsh-app\">").expect("the list");
        let (list, rest) = rest.split_once("</script>").expect("its end");
        assert_eq!(rest, "<p>");
        let list: Value = serde_json::from_str(list).expect("it is JSON");
        let expected = json!({
            "id": "player",
            "assets": {
                "own.png": "own.1.png",
                "ui/丘 1.png": "game/ui/%E4%B8%98%201.png",
                "ui/Brand.TTF": "game/ui/Brand.TTF",
            },
            "fonts": ["ui/Brand.TTF"],
        });
        assert_eq!(list, expected);
    }

    #[test]
    fn a_page_without_a_list_is_no_player_for_screens_with_files() {
        let page = "<title>Player</title>";
        assert_eq!(with_files(page, &[]).expect("a page"), page);
        assert!(with_files(page, &["ui/map.png".to_owned()]).is_err());
    }

    #[test]
    fn a_plist_gets_the_games_strings() {
        let plist =
            "<key>CFBundleName</key>\n<string>Player</string><key>Other</key><string>x</string>";
        let edited = with_plist_string(plist, "CFBundleName", "Mine");
        assert_eq!(
            edited,
            "<key>CFBundleName</key>\n<string>Mine</string><key>Other</key><string>x</string>"
        );
        assert_eq!(with_plist_string(plist, "Missing", "Mine"), plist);
    }
}
