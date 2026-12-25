//! `cargo xtask dist`: a release of Kuroko for this system.
//!
//! What a writer needs is in one folder: Studio, the `kuroko` command, the
//! server for agents, the players that games are exported from, and the `nsh`
//! command for screens that a game brings itself. Players for systems this one
//! cannot build for come from their own systems, as archives, and are fetched
//! when somebody exports for them.

use std::{
    collections::BTreeMap,
    env, fs,
    fs::File,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, bail, ensure};
use kuroko_tools::{
    archive,
    fetch::{Archive, PLAYERS, Players, SOURCE, Source, VERSION},
    files, keys,
    player::{self, Target},
};

use crate::{installer, notes};

/// What Studio is called, and its package.
const STUDIO: &str = "Kuroko Studio";
const STUDIO_PACKAGE: &str = "packages/kuroko-studio-ui";

/// The folders that a release adds to Studio's.
const FOLDERS: &[&str] = &["players", "tools", "skills"];

/// Where releases are uploaded to, unless told otherwise.
const RELEASES: &str = "https://github.com/AuroraZiling/Kuroko/releases/download";

/// What to make.
pub(crate) struct Options {
    /// The folder for it.
    pub(crate) out: PathBuf,
    /// The players that travel with it, or none for all that can be made here.
    pub(crate) players: Vec<Target>,
    /// Make nothing but the archives of the players.
    pub(crate) players_only: bool,
    /// The file with the secret key.
    pub(crate) key: Option<PathBuf>,
    /// Where the files are uploaded to.
    pub(crate) url: Option<String>,
}

fn say(what: &str) {
    eprintln!("  {what}");
}

/// The system that this runs on.
fn here() -> anyhow::Result<Target> {
    let mut all = Target::ALL.into_iter();
    let here = all.find(|target| target.name() == env::consts::OS);
    here.context("Kuroko makes no release for this system")
}

pub(crate) fn run(options: &Options) -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let here = here()?;
    let out = std::path::absolute(&options.out)?;
    fs::create_dir_all(&out)?;
    let key = options.key.as_deref().map(keys::read).transpose()?;

    // First what may be missing: the rest takes minutes.
    let changelog = root.join("CHANGELOG.md");
    let notes = match changelog.is_file() {
        true => Some(notes::of(&fs::read_to_string(&changelog)?, VERSION)?),
        false => None,
    };
    let cargo = || {
        let mut cargo = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        cargo.current_dir(&root);
        cargo
    };
    say("Loading the saves of this version and of those before");
    let saves = [
        "test",
        "-p",
        "kuroko-runtime",
        "--test",
        "runtime",
        "releases::",
    ];
    finish(cargo().args(saves)).context("the promise about saves: see COMPATIBILITY.md")?;

    let wanted = match &options.players[..] {
        [] => Target::ALL
            .into_iter()
            .filter(|target| target.builds_here())
            .collect(),
        named => named.to_vec(),
    };
    let mut players = Vec::new();
    for target in wanted {
        let player = player::find_for_release(&say, target)?;
        let file = out.join(Archive::name(target));
        say(&format!("Writing {}", file.display()));
        archive::tar_gz(&player, "", File::create(&file)?)?;
        players.push((target, player));
    }
    let list = listed(&out)?;
    if let Some(key) = &key {
        list.write(&out, key)?;
    }
    if options.players_only {
        eprintln!("The players are in {}", out.display());
        return Ok(());
    }

    say("Building the programs");
    let programs = ["kuroko-cli", "kuroko-mcp"];
    finish(
        cargo()
            .args(["build", "--release"])
            .args(programs.map(|name| format!("--package={name}"))),
    )?;
    say("Packaging Studio");
    let nsh = nsh()?;
    let build = out.join(".build");
    if build.is_dir() {
        fs::remove_dir_all(&build)?;
    }
    finish(
        Command::new(&nsh)
            .args(["package", "--target", here.name(), "-o"])
            .arg(&build)
            .current_dir(root.join(STUDIO_PACKAGE)),
    )?;
    let studio = studio(&build)?;
    let (programs, resources) = match here {
        Target::Macos => (
            studio.join("Contents/MacOS"),
            studio.join("Contents/Resources"),
        ),
        _ => (studio.clone(), studio.clone()),
    };

    say("Putting it together");
    let release = root.join("target/release");
    for name in ["kuroko", "kuroko-mcp"] {
        let file = format!("{name}{}", env::consts::EXE_SUFFIX);
        files::copy(&release.join(&file), &programs.join(&file))?;
    }
    for (target, player) in &players {
        files::copy_all(player, &resources.join("players").join(target.name()))?;
    }
    if let Some(key) = &key {
        let url = options.url.clone();
        let source = Source {
            url: url.unwrap_or_else(|| format!("{RELEASES}/v{VERSION}/")),
            public_key: key.public().to_string(),
        };
        let source = format!("{}\n", serde_json::to_string_pretty(&source)?);
        files::write(&resources.join("players").join(SOURCE), source)?;
    }
    let tools = resources.join("tools");
    files::copy(&nsh, &tools.join(format!("nsh{}", env::consts::EXE_SUFFIX)))?;
    files::copy_all(&type_checker()?, &tools.join("typescript"))?;
    files::copy_all(&root.join("skills"), &resources.join("skills"))?;
    for text in ["LICENSE", "COMPATIBILITY.md"] {
        files::copy(&root.join(text), &resources.join(text))?;
    }
    if notes.is_some() {
        files::copy(&changelog, &resources.join("CHANGELOG.md"))?;
    }

    let name = format!("Kuroko-{VERSION}-{}-{}", here.name(), env::consts::ARCH);
    let packed = pack(here, &studio, &out, &name)?;
    let mut made = vec![packed];
    if here == Target::Windows {
        made.push(install(&build, &name, &out)?);
    }
    if let Some(notes) = &notes {
        files::write(&out.join("notes.md"), format!("{notes}\n"))?;
    }

    println!("Kuroko {VERSION} is in {}:", out.display());
    let archives = list.players.values().map(|player| player.file.clone());
    for file in made.into_iter().flatten().chain(archives) {
        println!("  {file}");
    }
    match &key {
        Some(_) => println!(
            "  {PLAYERS} and its signature\n\nUpload them to a release named `v{VERSION}`{}.",
            match notes {
                Some(_) => ", with `notes.md` as its text",
                None => "",
            }
        ),
        None => println!(
            "\nWithout a key (`--key`), Studio cannot fetch the players that are not in it."
        ),
    }
    Ok(())
}

/// The archives of players that are in `out`, whoever made them.
fn listed(out: &Path) -> anyhow::Result<Players> {
    let mut players = BTreeMap::new();
    for target in Target::ALL {
        let file = out.join(Archive::name(target));
        if file.is_file() {
            players.insert(target, Archive::of(&file)?);
        }
    }
    let version = VERSION.to_owned();
    Ok(Players { version, players })
}

/// Studio in what `nsh package` wrote.
fn studio(build: &Path) -> anyhow::Result<PathBuf> {
    let entries = fs::read_dir(build)?.filter_map(Result::ok);
    let mut folders = entries
        .map(|entry| entry.path())
        .filter(|path| path.is_dir());
    folders.next().context("`nsh package` left no Studio")
}

/// The archive of the release. Apps for macOS have to be signed and packed on
/// a Mac, by the one whose name is on them.
fn pack(here: Target, studio: &Path, out: &Path, name: &str) -> anyhow::Result<Option<String>> {
    let file = match here {
        Target::Windows => format!("{name}.zip"),
        Target::Linux => format!("{name}.tar.gz"),
        Target::Macos | Target::Web => {
            println!("Sign and notarize {}, then pack it.", studio.display());
            return Ok(None);
        }
    };
    say(&format!("Writing {file}"));
    let to = File::create(out.join(&file))?;
    match here {
        Target::Windows => archive::zip(studio, STUDIO, to)?,
        _ => archive::tar_gz(studio, STUDIO, to)?,
    }
    Ok(Some(file))
}

/// The installer, or its script where Inno Setup is missing.
fn install(build: &Path, name: &str, out: &Path) -> anyhow::Result<Option<String>> {
    let entries = fs::read_dir(build)?.filter_map(Result::ok);
    let mut scripts = entries
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|end| end == "iss"));
    let script = scripts.next().context("`nsh package` left no script")?;
    let setup = format!("{name}-setup");
    let text = installer::complete(&fs::read_to_string(&script)?, &setup, FOLDERS)?;
    files::write(&script, text)?;
    say("Making the installer");
    if installer::compile(&script)? {
        let file = format!("{setup}.exe");
        let made = script.with_file_name("Output").join(&file);
        let made = if made.is_file() {
            made
        } else {
            script.with_file_name(&file)
        };
        fs::rename(&made, out.join(&file)).context("Inno Setup left no installer")?;
        return Ok(Some(file));
    }
    println!(
        "There is no installer, because Inno Setup 6 (https://jrsoftware.org/isinfo.php) is not \
         here. Install it and run this again, or compile {} elsewhere, with the folder beside it.",
        script.display()
    );
    Ok(None)
}

fn finish(command: &mut Command) -> anyhow::Result<()> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command
        .stdout(std::io::stderr())
        .status()
        .with_context(|| format!("cannot run `{name}`"))?;
    ensure!(status.success(), "`{name}` failed");
    Ok(())
}

/// The program `nsh`. It is copied into the release: it has to be the version
/// that the players are made with.
pub(crate) fn nsh() -> anyhow::Result<PathBuf> {
    let named = env::var_os("KUROKO_NSH").map(PathBuf::from);
    let path = env::var_os("PATH").unwrap_or_default();
    let name = format!("nsh{}", env::consts::EXE_SUFFIX);
    let mut found = env::split_paths(&path).map(|folder| folder.join(&name));
    let nsh = named.or_else(|| found.find(|file| file.is_file()));
    nsh.context("this needs the `nsh` command (https://nsh.dev)")
}

/// The type checker that `nsh` fetched for itself.
fn type_checker() -> anyhow::Result<PathBuf> {
    let variable = |name: &str| env::var_os(name).map(PathBuf::from);
    let cache = variable("NSH_CACHE").or_else(|| {
        if cfg!(windows) {
            Some(variable("LOCALAPPDATA")?.join("nsh"))
        } else if cfg!(target_os = "macos") {
            Some(variable("HOME")?.join("Library/Caches/nsh"))
        } else {
            let base = variable("XDG_CACHE_HOME");
            let base = base.or_else(|| Some(variable("HOME")?.join(".cache")));
            Some(base?.join("nsh"))
        }
    });
    let cache = cache.context("`nsh` has no cache here")?;
    let mut found: Vec<_> = fs::read_dir(&cache)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| archive::name(path).starts_with("typescript-"))
        .collect();
    // The newest is that of the newest `nsh`, which packaged Studio just now.
    found.sort_by_key(|path| fs::metadata(path).and_then(|at| at.modified()).ok());
    match found.pop() {
        Some(checker) => Ok(checker),
        None => bail!(
            "`nsh` has not fetched its type checker into `{}`: run `nsh check` in {STUDIO_PACKAGE}",
            cache.display()
        ),
    }
}
