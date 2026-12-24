//! The installer for Windows, from the script of `nsh package`.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, ensure};

/// Lets the script of `nsh package` install and remove what a release adds to
/// the app's folder. It installs the whole folder already, but would leave the
/// files of an earlier version there that this one no longer has.
pub(crate) fn complete(script: &str, name: &str, folders: &[&str]) -> anyhow::Result<String> {
    let mut found = [false; 2];
    let mut lines = Vec::new();
    for line in script.lines() {
        if line.starts_with("OutputBaseFilename=") {
            found[0] = true;
            lines.push(format!("OutputBaseFilename={name}"));
            continue;
        }
        lines.push(line.to_owned());
        if line == "[InstallDelete]" {
            found[1] = true;
            lines.extend(
                folders
                    .iter()
                    .map(|folder| format!("Type: filesandordirs; Name: \"{{app}}\\{folder}\"")),
            );
        }
    }
    ensure!(
        found == [true; 2],
        "`nsh package` writes another installer script than it did"
    );
    lines.push(String::new());
    Ok(lines.join("\r\n"))
}

/// Compiles the script to an installer, if Inno Setup is here.
pub(crate) fn compile(script: &Path) -> anyhow::Result<bool> {
    let Some(compiler) = compiler() else {
        return Ok(false);
    };
    let done = Command::new(&compiler)
        .args(["/Q".as_ref(), script.as_os_str()])
        .output()
        .with_context(|| format!("cannot run `{}`", compiler.display()))?;
    ensure!(
        done.status.success(),
        "Inno Setup failed:\n{}{}",
        String::from_utf8_lossy(&done.stdout),
        String::from_utf8_lossy(&done.stderr)
    );
    Ok(true)
}

/// Where Inno Setup's own installer puts its compiler, or the search path.
fn compiler() -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<_> = env::split_paths(&path).collect();
    for base in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        let base = env::var_os(base).map(PathBuf::from);
        folders.extend(base.iter().flat_map(|base| {
            ["Inno Setup 6", "Programs/Inno Setup 6"].map(|folder| base.join(folder))
        }));
    }
    let mut files = folders.iter().map(|folder| folder.join("ISCC.exe"));
    files.find(|file| fs::metadata(file).is_ok_and(|file| file.is_file()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_upgrade_leaves_nothing_of_the_old_version() {
        let script = "[Setup]\nOutputBaseFilename=Kuroko-Studio-setup\n[InstallDelete]\nType: a\n";
        let complete = super::complete(script, "Kuroko-1", &["players", "tools"]).unwrap();
        let expected = [
            "[Setup]",
            "OutputBaseFilename=Kuroko-1",
            "[InstallDelete]",
            r#"Type: filesandordirs; Name: "{app}\players""#,
            r#"Type: filesandordirs; Name: "{app}\tools""#,
            "Type: a",
            "",
        ];
        assert_eq!(complete, expected.join("\r\n"));
        assert!(super::complete("[Setup]\n", "Kuroko-1", &[]).is_err());
    }
}
