//! What a release of Kuroko brings beside its programs: ready players in
//! `players/`, and in `tools/` the `nsh` command and its type checker, for the
//! screens that a game brings itself.

use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

/// Names the `nsh` command, for one that is kept elsewhere.
const NSH_VARIABLE: &str = "KUROKO_NSH";

/// The type checker of `nsh`, below the folder `typescript`.
const TSC: &str = match cfg!(windows) {
    true => "package/lib/tsc.exe",
    false => "package/lib/tsc",
};

/// Every place for `part`: by this program, and in the resources of its app on
/// macOS, where only programs may be by the program.
pub(crate) fn places(part: &str) -> Vec<PathBuf> {
    let program = env::current_exe().ok();
    let folder = program.as_deref().and_then(Path::parent);
    let Some(folder) = folder else {
        return Vec::new();
    };
    let mut places = vec![folder.join(part)];
    if cfg!(target_os = "macos") {
        places.push(folder.join("../Resources").join(part));
    }
    places
}

/// The `nsh` command: the one named by `KUROKO_NSH`, the one of this release,
/// which fits its players, or the one that is installed.
pub(crate) fn nsh() -> Command {
    let named = env::var_os(NSH_VARIABLE).filter(|path| !path.is_empty());
    command(named.map(PathBuf::from), &places("tools"))
}

fn command(named: Option<PathBuf>, tools: &[PathBuf]) -> Command {
    let there = |file: &str| {
        let mut files = tools.iter().map(|tools| tools.join(file));
        files.find(|file| file.is_file())
    };
    let own = || there(&format!("nsh{}", env::consts::EXE_SUFFIX));
    let mut command = Command::new(named.or_else(own).unwrap_or_else(|| "nsh".into()));
    // `nsh` fetches the type checker when it first needs it. With this one,
    // screens are checked without a network as well.
    if env::var_os("NSH_TSC").is_none()
        && let Some(checker) = there(&format!("typescript/{TSC}"))
    {
        command.env("NSH_TSC", checker);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nsh_of_the_release_is_used_first() {
        let tools = tempfile::tempdir().expect("a folder");
        let places = [tools.path().join("not there"), tools.path().to_owned()];
        assert_eq!(command(None, &places).get_program(), "nsh");
        let own = tools.path().join(format!("nsh{}", env::consts::EXE_SUFFIX));
        let checker = tools.path().join("typescript").join(TSC);
        for file in [&own, &checker] {
            crate::files::write(file, "").expect("written");
        }
        let found = command(None, &places);
        assert_eq!(found.get_program(), own);
        if env::var_os("NSH_TSC").is_none() {
            let set: Vec<_> = found
                .get_envs()
                .map(|(name, at)| (name, at.map(Path::new)))
                .collect();
            assert_eq!(set, [("NSH_TSC".as_ref(), Some(&*checker))]);
        }
        assert_eq!(command(Some("mine".into()), &places).get_program(), "mine");
    }
}
