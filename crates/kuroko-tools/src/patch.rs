//! `kuroko export --patch-from`: a pack with what changed since an export,
//! as a patch for its players or as extra content.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use kuroko_files::{BUNDLE, GameFiles, Layer, PACK_FILE, PACK_FORMAT, PackInfo, sha256};
use kuroko_project::{MANIFEST_FILE, Manifest, ProjectBundle};
use semver::{Version, VersionReq};
use serde::Serialize;

use crate::assets::{Assets, KindSize};
use crate::export::{Draft, Marker};
use crate::{Finding, Game, Progress, files, keys};

/// What kind of pack to make.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The export the players have.
    pub from: PathBuf,
    /// The file with the author's secret key.
    pub key: PathBuf,
    /// The id of the extra content; without one it is a patch.
    pub extra: Option<String>,
    /// What the player calls it (default: the version of a patch, the id of
    /// extra content).
    pub title: Option<String>,
    /// The versions of the game it can lie over (default: the export's, and
    /// for extra content those compatible with it).
    pub fits: Option<String>,
}

/// What was made.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Whether the pack was made.
    pub ok: bool,
    /// Its folder.
    pub out: String,
    /// What it says of itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack: Option<PackInfo>,
    /// The texts of the game it changes.
    pub texts: Vec<String>,
    /// What its assets weigh, kind by kind.
    pub assets: Vec<KindSize>,
    /// Its size.
    pub bytes: u64,
    /// The errors that kept it from being made.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Finding>,
}

/// Makes a pack in the folder `out` that turns the export `options.from` into
/// the game in `dir` as it is now.
pub fn run(
    progress: Progress<'_>,
    dir: &Path,
    options: &Options,
    out: &Path,
) -> anyhow::Result<Report> {
    let game = Game::open(dir)?;
    let mut report = Report {
        ok: false,
        out: files::slashes(out),
        pack: None,
        texts: Vec::new(),
        assets: Vec::new(),
        bytes: 0,
        diagnostics: game.errors(),
    };
    if !report.diagnostics.is_empty() {
        return Ok(report);
    }
    let manifest = &game.project().manifest;
    let old = Shipped::open(&options.from)?;
    old.check(manifest, dir)?;
    let key = keys::read(&options.key)?;
    let public = old.manifest.updates.public_key.as_deref();
    if public != Some(&*key.public().to_string()) {
        bail!(
            "the players of `{}` take packs of another key than `{}`",
            options.from.display(),
            options.key.display()
        );
    }
    let mut info = info(manifest, &old.manifest, options)?;

    let draft = Draft::new(out, PACK_FILE)?;
    let made = draft.made();
    let mut assets = Assets::gather(progress, &game, dir, &draft.pictures())?;
    progress("Comparing it with the export");
    let mut bundle = ProjectBundle::new(&game.source)?;
    bundle.assets.retain(|file| !assets.left_out.contains(file));
    let (mut over, removed) = bundle.since(&old.bundle);
    assets.keep(|file, source| {
        if !old.bundle.assets.iter().any(|known| known == file) {
            return Ok(true);
        }
        let known = old.files.sha256(file)?;
        let is_known =
            |path: &Path| -> std::io::Result<bool> { Ok(sha256(&fs::read(path)?) == known) };
        Ok(!is_known(source)? && !is_known(&dir.join(file))?)
    })?;
    over.assets = assets.paths().cloned().collect();
    over.stored.clone_from(&assets.stored);
    match &info.makes {
        Some(_) => info.removed = removed,
        // The game keeps its version, and what the project has no longer.
        None => without_version(&mut over)?,
    }
    if over.files.is_empty() && over.assets.is_empty() && info.removed.is_empty() {
        bail!("nothing changed since `{}`", options.from.display());
    }

    files::write(&made.join(BUNDLE), serde_json::to_string(&over)?)?;
    assets.write(&made, true)?;
    let info = info
        .seal(&made, &key)
        .with_context(|| format!("cannot sign `{}`", made.display()))?;
    draft.finish()?;
    for file in files::list(out)? {
        report.bytes += fs::metadata(out.join(file))?.len();
    }
    report.ok = true;
    report.texts = over.files.into_keys().collect();
    report.assets = assets.sizes();
    report.pack = Some(info);
    Ok(report)
}

/// An export that players have.
struct Shipped {
    marker: Marker,
    manifest: Manifest,
    bundle: ProjectBundle,
    files: GameFiles,
    name: String,
}

impl Shipped {
    fn open(folder: &Path) -> anyhow::Result<Self> {
        let marker = Marker::read(folder)?;
        let data = marker.data(folder)?;
        let read = || -> anyhow::Result<_> {
            let text = fs::read_to_string(data.join(BUNDLE))?;
            let bundle: ProjectBundle = serde_json::from_str(&text)?;
            let manifest = bundle.files.get(MANIFEST_FILE).context("it has no game")?;
            let manifest: Manifest = serde_json::from_str(manifest)?;
            let ground = Layer::exported(&data, bundle.stored.clone())?;
            Ok((manifest, bundle, GameFiles::new(ground)))
        };
        let (manifest, bundle, files) =
            read().with_context(|| format!("cannot read the export `{}`", folder.display()))?;
        Ok(Self {
            marker,
            manifest,
            bundle,
            files,
            name: folder.display().to_string(),
        })
    }

    /// Whether a pack can turn it into the game in `dir`.
    fn check(&self, manifest: &Manifest, dir: &Path) -> anyhow::Result<()> {
        let Self { marker, name, .. } = self;
        if self.manifest.id != manifest.id {
            bail!("`{name}` is the game `{}`", self.manifest.id);
        }
        if self.manifest.updates.public_key.is_none() {
            bail!(
                "the players of `{name}` take no packs: its `kuroko.json` had no \
                 `updates.public_key`"
            );
        }
        let series = |version: &str| {
            let numbers = version.split('.').take(2);
            numbers.map(str::to_owned).collect::<Vec<_>>()
        };
        let mine = env!("CARGO_PKG_VERSION");
        if series(&marker.kuroko) != series(mine) {
            bail!(
                "`{name}` is an export of Kuroko {}, whose player may not know what a game of \
                 {mine} says; release an update with `kuroko release` instead",
                marker.kuroko
            );
        }
        if marker.ui != crate::ui::digest(dir)? {
            bail!(
                "the game's own screens in `ui/` changed since `{name}`, and they are a part of \
                 the program; release an update with `kuroko release` instead"
            );
        }
        Ok(())
    }
}

fn info(manifest: &Manifest, old: &Manifest, options: &Options) -> anyhow::Result<PackInfo> {
    let parse = |version: &str| {
        Version::parse(version)
            .with_context(|| format!("the version `{version}` is not three numbers, like `1.2.0`"))
    };
    let (version, from) = (parse(&manifest.version)?, parse(&old.version)?);
    if options.extra.is_none() && version <= from {
        bail!(
            "the game is version {version}, and the export {from}; give the game a higher \
             version in {MANIFEST_FILE}, or make it extra content with `--extra`"
        );
    }
    let id = match &options.extra {
        Some(id) if !is_id(id) => bail!("`{id}` is no id: use letters, digits, `-` and `_`"),
        Some(id) => id.clone(),
        None => format!("update-{version}"),
    };
    let title = options
        .title
        .clone()
        .unwrap_or_else(|| match options.extra {
            Some(_) => id.clone(),
            None => format!("{} {version}", manifest.title),
        });
    let fits = options.fits.clone().unwrap_or_else(|| match options.extra {
        Some(_) => format!("^{from}"),
        None => format!("={from}"),
    });
    let fits = VersionReq::parse(&fits)
        .with_context(|| format!("`{fits}` says no versions; write them like `>=1.0.0, <2`"))?;
    let info = PackInfo {
        format: PACK_FORMAT,
        id,
        title,
        makes: options.extra.is_none().then(|| version.clone()),
        version,
        game: manifest.id.clone(),
        fits,
        removed: Vec::new(),
        files: Default::default(),
        signature: None,
    };
    if info.check_version(&old.version).is_err() {
        bail!(
            "the export is version {from}, which `{}` leaves out",
            info.fits
        );
    }
    Ok(info)
}

fn is_id(id: &str) -> bool {
    let known = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !id.is_empty() && id.chars().all(known)
}

/// Takes the game's version out of what a pack changes.
fn without_version(over: &mut ProjectBundle) -> anyhow::Result<()> {
    let Some(text) = over.files.get_mut(MANIFEST_FILE) else {
        return Ok(());
    };
    let mut change: serde_json::Map<String, serde_json::Value> = serde_json::from_str(text)?;
    change.remove("version");
    if change.is_empty() {
        over.files.remove(MANIFEST_FILE);
    } else {
        *text = serde_json::to_string(&change)?;
    }
    Ok(())
}
