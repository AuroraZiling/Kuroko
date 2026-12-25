//! `kuroko release`: what an author puts on the web for one version of a
//! game: an archive for each system and, for a game with updates, the signed
//! list of them that players ask, with patches from earlier versions.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufWriter, Read as _},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, bail};
use flate2::read::GzDecoder;
use kuroko_files::Key;
use kuroko_project::Manifest;
use nsh_updater::{Asset, Delta, MANIFEST, SIGNATURE, delta};
use semver::Version;
use serde::Serialize;

use crate::{
    Finding, Progress, archive,
    assets::Assets,
    export::{Draft, MARKER, Ready, file_name},
    files, keys,
    player::{self, Target},
};

/// Where a release is put together, inside its folder.
const WORK: &str = ".kuroko-release";
/// From how many earlier versions an installed game fetches only what changed.
const PATCHES: usize = 3;

/// What to release.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The systems. Those whose archives of this version are in the folder
    /// already are released as well.
    pub targets: Vec<Target>,
    /// The file with the author's secret key, for a game with updates.
    pub key: Option<PathBuf>,
    /// The file that says what is new, for players to read before an update.
    pub notes: Option<PathBuf>,
    /// The address of the folder the files are uploaded to (default: that of
    /// the release `v<version>` on GitHub, or of the list of versions).
    pub base_url: Option<String>,
}

/// What was made.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Whether it was made.
    pub ok: bool,
    /// The folder.
    pub out: String,
    /// The version.
    pub version: String,
    /// The archives of this version, those that were there included.
    pub archives: Vec<Released>,
    /// Whether players hear of it: the list of versions was written.
    pub announced: bool,
    /// The errors that kept it from being made.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Finding>,
}

/// One archive.
#[derive(Debug, Clone, Serialize)]
pub struct Released {
    /// Its name.
    pub file: String,
    /// The system, such as `windows-x86_64` or `web`.
    pub platform: String,
    /// Its size.
    pub bytes: u64,
    /// The patches from earlier versions.
    pub patches: Vec<Patch>,
}

/// What an installed game fetches to become this version.
#[derive(Debug, Clone, Serialize)]
pub struct Patch {
    /// The version it is.
    pub from: String,
    /// The patch.
    pub file: String,
    /// Its size.
    pub bytes: u64,
}

/// Puts the archives of the game in `dir` into the folder `out`, beside those
/// of its earlier versions.
pub fn run(
    progress: Progress<'_>,
    dir: &Path,
    options: &Options,
    out: &Path,
) -> anyhow::Result<Report> {
    let (ready, errors) = Ready::new(dir)?;
    let manifest = &ready.game.project().manifest;
    let mut report = Report {
        ok: errors.is_empty(),
        out: files::slashes(out),
        version: manifest.version.clone(),
        archives: Vec::new(),
        announced: false,
        diagnostics: errors,
    };
    if !report.ok {
        return Ok(report);
    }
    if options.targets.contains(&Target::Macos) {
        bail!(
            "an app for macOS has to be signed first: export it, sign it on a Mac, and put it into \
             the release's folder as `{}`",
            archive_name(manifest, "macos-aarch64", "tar.gz")
        );
    }
    let updates = &manifest.updates;
    let key = match (&options.key, updates.has_source()) {
        (Some(path), true) => {
            let key = keys::read(path)?;
            if updates.public_key.as_deref() != Some(&*key.public().to_string()) {
                bail!(
                    "`{}` is not the key of `updates.public_key` in `kuroko.json`",
                    path.display()
                );
            }
            Some((key, path))
        }
        (None, true) => {
            bail!("players only take updates that are signed: name the key with `--key`")
        }
        _ => None,
    };

    let work = out.join(WORK);
    clean(&work)?;
    if !options.targets.is_empty() {
        let assets = Assets::gather(progress, &ready.game, dir, &work.join("pictures"))?;
        let title = file_name(&manifest.title);
        for &target in &options.targets {
            let folder = work.join(target.name()).join(&title);
            let player = player::find_for_release(progress, target)?;
            let draft = Draft::new(&folder, MARKER)?;
            let made = ready.export(progress, &player, &assets, target, draft)?;
            let (platform, format) = match target {
                Target::Web => ("web".to_owned(), "zip"),
                Target::Windows => (platform(target, &folder.join(&made.entry))?, "zip"),
                _ => (platform(target, &folder.join(&made.entry))?, "tar.gz"),
            };
            let name = archive_name(manifest, &platform, format);
            progress(&format!("Packing {name}"));
            pack(target, &folder, &title, &work.join(&name))?;
            files::rename(&work.join(&name), &out.join(&name))
                .with_context(|| format!("cannot replace `{}`", out.join(&name).display()))?;
        }
    }
    let shelf = Shelf::read(out, manifest)?;
    let Some(current) = shelf.of.get(&version(manifest)?) else {
        clean(&work)?;
        bail!(
            "there is no archive of version {}: name a target",
            manifest.version
        );
    };
    let mut known = nsh_updater::Manifest::default();
    for (platform, file) in current {
        let mut released = Released {
            file: file.clone(),
            platform: platform.clone(),
            bytes: fs::metadata(out.join(file))?.len(),
            patches: Vec::new(),
        };
        if platform != "web" && key.is_some() {
            let base = base_url(manifest, options);
            let (asset, patches) = describe(
                progress,
                out,
                file,
                &shelf.before(platform, manifest)?,
                &work,
                &base,
            )?;
            known.platforms.insert(platform.clone(), asset);
            released.patches = patches;
        }
        report.archives.push(released);
    }
    clean(&work)?;
    if let Some((key, path)) = key
        && !known.platforms.is_empty()
    {
        known.id.clone_from(&manifest.id);
        known.version.clone_from(&manifest.version);
        known.notes = match &options.notes {
            Some(notes) => Some(
                fs::read_to_string(notes)
                    .with_context(|| format!("cannot read `{}`", notes.display()))?,
            ),
            None => None,
        };
        announce(&known, &key, out).with_context(|| format!("`{}`", path.display()))?;
        report.announced = true;
    }
    Ok(report)
}

/// Writes the list of versions and its signature.
fn announce(known: &nsh_updater::Manifest, key: &Key, out: &Path) -> anyhow::Result<()> {
    let bytes = serde_json::to_vec_pretty(known)?;
    let signature = nsh_updater::sign(&key.to_text(), &bytes)?;
    nsh_updater::verify(&key.public().to_string(), &bytes, signature.as_bytes())?;
    files::write(&out.join(MANIFEST), bytes)?;
    files::write(&out.join(SIGNATURE), format!("{signature}\n"))
}

/// The entry of an archive in the list of versions; writes the patches from
/// `earlier` archives beside it.
fn describe(
    progress: Progress<'_>,
    out: &Path,
    file: &str,
    earlier: &[(Version, String)],
    work: &Path,
    base_url: &str,
) -> anyhow::Result<(Asset, Vec<Patch>)> {
    let path = out.join(file);
    let bytes = fs::read(&path).with_context(|| format!("cannot read `{}`", path.display()))?;
    let mut asset = Asset::default();
    asset.url = format!("{base_url}{file}");
    asset.sha256 = Some(nsh_updater::sha256(&bytes));
    asset.size = Some(bytes.len() as u64);
    let mut patches = Vec::new();
    if earlier.is_empty() {
        return Ok((asset, patches));
    }
    // What an update leaves behind, as the updater writes it.
    let mut result = Vec::new();
    if file.ends_with(".tar.gz") {
        GzDecoder::new(&bytes[..]).read_to_end(&mut result)?;
    } else {
        delta::tree(&unpacked(&path, &work.join("new"))?, &mut result)?;
    }
    let digest = nsh_updater::sha256(&result);
    for (from, old) in earlier {
        progress(&format!("Comparing it with {old}"));
        let folder = work.join(format!("old-{from}-{file}"));
        let mut base = Vec::new();
        let base_digest = delta::base(&unpacked(&out.join(old), &folder)?, &mut base)?;
        let mut patch = Vec::new();
        delta::make(&base, &result, &mut patch)?;
        clean(&folder)?;
        // One that saves little is not worth the trouble.
        if patch.len() * 10 > bytes.len() * 9 {
            continue;
        }
        let stem = file.trim_end_matches(".tar.gz").trim_end_matches(".zip");
        let name = format!("{stem}.from-{from}.patch");
        files::write(&out.join(&name), &patch)?;
        let mut entry = Delta::default();
        entry.from = from.to_string();
        entry.base = base_digest;
        entry.url = format!("{base_url}{name}");
        entry.sha256 = nsh_updater::sha256(&patch);
        entry.size = patch.len() as u64;
        entry.result.clone_from(&digest);
        asset.deltas.push(entry);
        patches.push(Patch {
            from: from.to_string(),
            file: name,
            bytes: patch.len() as u64,
        });
    }
    clean(&work.join("new"))?;
    Ok((asset, patches))
}

/// Unpacks an archive into `into`; the one folder in it.
fn unpacked(path: &Path, into: &Path) -> anyhow::Result<PathBuf> {
    clean(into)?;
    archive::unpack(path, into)?;
    let entries: Vec<_> = fs::read_dir(into)?.collect::<Result<_, _>>()?;
    match &entries[..] {
        [app] if app.path().is_dir() => Ok(app.path()),
        _ => bail!("`{}` has more in it than one folder", path.display()),
    }
}

fn pack(target: Target, folder: &Path, title: &str, to: &Path) -> anyhow::Result<()> {
    let out = File::create(to).with_context(|| format!("cannot write `{}`", to.display()))?;
    let mut out = BufWriter::new(out);
    match target {
        // A host of games looks for the page at the top.
        Target::Web => archive::zip(folder, "", &mut out),
        Target::Windows => archive::zip(folder, title, &mut out),
        _ => archive::tar_gz(folder, title, &mut out),
    }?;
    out.into_inner()?.sync_all()?;
    Ok(())
}

/// The archives in a folder.
struct Shelf {
    /// Their names, by version and platform.
    of: BTreeMap<Version, BTreeMap<String, String>>,
}

impl Shelf {
    fn read(folder: &Path, manifest: &Manifest) -> anyhow::Result<Self> {
        let mut shelf = Self {
            of: BTreeMap::new(),
        };
        let start = format!("{}-", slug(manifest));
        for file in files::list(folder)? {
            let file = files::slashes(&file);
            let name = file.strip_prefix(&start);
            let name = name.and_then(|name| {
                name.strip_suffix(".zip")
                    .or_else(|| name.strip_suffix(".tar.gz"))
            });
            let Some((version, platform)) = name.and_then(split) else {
                continue;
            };
            let platforms = shelf.of.entry(version).or_default();
            platforms.insert(platform.to_owned(), file);
        }
        Ok(shelf)
    }

    /// The archives for `platform` of the versions before this one, the
    /// newest first.
    fn before(
        &self,
        platform: &str,
        manifest: &Manifest,
    ) -> anyhow::Result<Vec<(Version, String)>> {
        let earlier = self.of.range(..version(manifest)?).rev();
        let earlier = earlier
            .filter_map(|(version, files)| Some((version.clone(), files.get(platform)?.clone())));
        Ok(earlier.take(PATCHES).collect())
    }
}

/// `1.2.0-beta.1-windows-x86_64` in two.
fn split(name: &str) -> Option<(Version, &str)> {
    const SYSTEMS: [&str; 4] = ["-web", "-windows-", "-linux-", "-macos-"];

    let at = SYSTEMS
        .iter()
        .filter_map(|system| name.rfind(system))
        .max()?;
    let version = Version::parse(&name[..at]).ok()?;
    Some((version, &name[at + 1..]))
}

fn version(manifest: &Manifest) -> anyhow::Result<Version> {
    let version = &manifest.version;
    Version::parse(version)
        .with_context(|| format!("the version `{version}` is not three numbers, like `1.2.0`"))
}

fn archive_name(manifest: &Manifest, platform: &str, format: &str) -> String {
    format!(
        "{}-{}-{platform}.{format}",
        slug(manifest),
        manifest.version
    )
}

/// The game's name in names of files that are addresses, too.
fn slug(manifest: &Manifest) -> String {
    let words = |text: &str| {
        let parts = text.split(|c: char| !c.is_ascii_alphanumeric());
        let parts: Vec<_> = parts.filter(|part| !part.is_empty()).collect();
        parts.join("-")
    };
    let title = words(&manifest.title);
    // A title in another script leaves nothing.
    match title.len() < 3 {
        true => words(manifest.id.rsplit('.').next().unwrap_or_default()),
        false => title,
    }
}

/// Where the files will be, ending in a slash; empty for beside the list.
fn base_url(manifest: &Manifest, options: &Options) -> String {
    match (&options.base_url, &manifest.updates.github) {
        (Some(url), _) => format!("{}/", url.trim_end_matches('/')),
        // The list is always that of the newest release, so the archives
        // would move away under somebody who is about to update.
        (None, Some(github)) => format!(
            "https://github.com/{github}/releases/download/v{}/",
            manifest.version
        ),
        (None, None) => String::new(),
    }
}

/// How the updater calls the system that `program` runs on.
fn platform(target: Target, program: &Path) -> anyhow::Result<String> {
    let mut start = Vec::new();
    File::open(program)
        .and_then(|file| file.take(4096).read_to_end(&mut start))
        .with_context(|| format!("cannot read `{}`", program.display()))?;
    let short = |at: usize| {
        start
            .get(at..at + 2)
            .map(|two| u16::from_le_bytes([two[0], two[1]]))
    };
    let machine = match target {
        Target::Windows => {
            let header = short(0x3c).map(usize::from);
            header.and_then(|header| short(header + 4))
        }
        _ => short(18),
    };
    let arch = match machine {
        Some(0xaa64 | 0xb7) => "aarch64",
        _ => "x86_64",
    };
    Ok(format!("{}-{arch}", target.name()))
}

fn clean(folder: &Path) -> anyhow::Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder)
            .with_context(|| format!("cannot remove `{}`", folder.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_the_version_and_the_system() {
        let read = |name: &str| {
            split(name).map(|(version, system)| (version.to_string(), system.to_owned()))
        };
        for (name, version, system) in [
            ("1.2.0-windows-x86_64", "1.2.0", "windows-x86_64"),
            (
                "1.2.0-beta.1-linux-aarch64",
                "1.2.0-beta.1",
                "linux-aarch64",
            ),
            ("0.1.0-web", "0.1.0", "web"),
        ] {
            assert_eq!(read(name), Some((version.to_owned(), system.to_owned())));
        }
        assert_eq!(read("two-1.2.0-web"), None);
        assert_eq!(read("1.2.0"), None);
    }
}
