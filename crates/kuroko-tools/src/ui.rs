//! A game's own screens: checks and compiles the TSX in `ui/` with the `nsh`
//! command.
//!
//! The work happens in `.kuroko/ui/` of the game: a small NSH project with a
//! copy of `ui/`, the player's theme tokens, the types of `kuroko/ui`, and a
//! generated module that registers what `ui/extensions.json` names and the parts
//! of the player the game brings itself.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Output as Finished;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

use anyhow::Context as _;
use kuroko_project::{CallKind, FieldType, Project, UI_PARTS};
use kuroko_script::Severity;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::finding::Finding;
use crate::game::Game;
use crate::{beside, files};

/// The folder of generated files in a game.
pub(crate) const BUILD_FOLDER: &str = ".kuroko";
const ENTRY: &str = "entry.ts";
/// The types a game's screens import, as the player declares them.
const TYPES: &str = include_str!("../../../packages/kuroko-player-ui/src/runtime/game-ui.ts");
/// Every token of the player's theme. The values follow the game when it runs.
const THEME: &str = include_str!("../../../packages/kuroko-player-ui/theme.json");
const TSCONFIG: &str = r#"{ "extends": "./.nsh/tsconfig.json", "include": ["**/*.ts", "**/*.tsx"] }
"#;

/// Whether a game's screens were checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UiCheck {
    /// The game has none.
    None,
    /// `nsh check` ran; its findings are among the others.
    Checked,
    /// They could not be checked.
    Skipped {
        /// Why.
        reason: String,
    },
}

/// A digest of the code of the game's own screens in `dir`: `None` without
/// any. What `extensions.json` says of them can change without them.
pub(crate) fn digest(dir: &Path) -> anyhow::Result<Option<String>> {
    let sources = dir.join("ui");
    if !sources.is_dir() {
        return Ok(None);
    }
    let mut text = String::new();
    for file in files::list(&sources)? {
        let name = files::slashes(&file);
        if name != "extensions.json" {
            let digest = kuroko_files::sha256(&fs::read(sources.join(&file))?);
            text.push_str(&format!("{digest} {name}\n"));
        }
    }
    Ok((!text.is_empty()).then(|| kuroko_files::sha256(text.as_bytes())))
}

/// The generated project.
pub struct UiProject {
    folder: PathBuf,
    id: String,
    /// The line of `entry.ts` that registers each module, and the module.
    registrations: Vec<(u32, String)>,
}

/// The JSON of `nsh check --format json`.
#[derive(Deserialize)]
struct NshReport {
    diagnostics: Vec<NshDiagnostic>,
}

#[derive(Deserialize)]
struct NshDiagnostic {
    code: String,
    severity: Severity,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    line: Option<u32>,
    #[serde(default)]
    column: Option<u32>,
    message: String,
}

impl UiProject {
    /// Writes the project, or gives `None` when the game has no TSX.
    pub fn prepare(game: &Game, dir: &Path) -> anyhow::Result<Option<Self>> {
        let sources = dir.join("ui");
        if !sources.is_dir() {
            return Ok(None);
        }
        let sources_list = files::list(&sources)?;
        let is_code = |path: &PathBuf| path.extension().is_some_and(|e| e == "ts" || e == "tsx");
        if !sources_list.iter().any(is_code) {
            return Ok(None);
        }
        let folder = std::path::absolute(dir)?.join(BUILD_FOLDER).join("ui");
        let (entry, registrations) = entry(game, dir);
        let id = format!("{}.ui", game.project().manifest.id);
        let manifest = json!({
            "name": "Game UI", "id": id, "version": "1.0.0", "build": 1,
            "entry": ENTRY, "theme": "theme.json",
        });
        files::write_changed(&folder.join("nsh.json"), format!("{manifest:#}\n"))?;
        files::write_changed(&folder.join("theme.json"), THEME)?;
        files::write_changed(&folder.join("tsconfig.json"), TSCONFIG)?;
        files::write_changed(&folder.join("kuroko-ui.d.ts"), types(game.project()))?;
        files::write_changed(&folder.join(ENTRY), entry)?;
        let kept: BTreeSet<_> = sources_list.into_iter().collect();
        for file in &kept {
            files::write_changed(&folder.join("ui").join(file), fs::read(sources.join(file))?)?;
        }
        if folder.join("ui").is_dir() {
            for file in files::list(&folder.join("ui"))? {
                if !kept.contains(&file) {
                    fs::remove_file(folder.join("ui").join(file))?;
                }
            }
        }
        Ok(Some(Self {
            folder,
            id,
            registrations,
        }))
    }

    /// Runs `nsh check`.
    pub fn check(&self) -> anyhow::Result<(Vec<Finding>, UiCheck)> {
        let finished = match nsh(&["check", "--format", "json"], &self.folder) {
            Ok(finished) => finished,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let reason = "the `nsh` command is not installed (https://nsh.dev)".to_owned();
                return Ok((Vec::new(), UiCheck::Skipped { reason }));
            }
            Err(error) => return Err(error).context("cannot run `nsh check`"),
        };
        let report: NshReport = serde_json::from_slice(&finished.stdout).with_context(|| {
            let said = String::from_utf8_lossy(&finished.stderr);
            format!("`nsh check` did not report: {}", said.trim())
        })?;
        let findings = report
            .diagnostics
            .into_iter()
            .map(|found| self.finding(found));
        Ok((findings.collect(), UiCheck::Checked))
    }

    /// What `nsh` found, at its place in the game.
    fn finding(&self, found: NshDiagnostic) -> Finding {
        let file = found
            .file
            .map(|file| file.replace('\\', "/"))
            .unwrap_or_default();
        let line = found.line.unwrap_or(1);
        // The generated module is wrong only where a module is not what
        // `ui/extensions.json` says.
        let module = self
            .registrations
            .iter()
            .find(|(at, _)| file == ENTRY && *at == line);
        let (file, line, col) = match module {
            Some((_, module)) => (module.clone(), 1, 1),
            None if file.starts_with("ui/") => (file, line, found.column.unwrap_or(1)),
            None => ("ui/extensions.json".to_owned(), 1, 1),
        };
        Finding {
            code: found.code,
            severity: found.severity,
            message: found.message,
            file,
            line,
            col,
            span: None,
            help: None,
        }
    }

    /// Compiles the screens for the web into `out`: one JavaScript module,
    /// `ui.js`, and the files they import, such as pictures and fonts.
    /// Returns the paths of those in `out`, which the module knows them by.
    pub fn bundle(&self, out: &Path) -> anyhow::Result<Vec<String>> {
        let folder = self.folder.join("out");
        // `nsh build` leaves what an earlier one made, and a screen may not
        // import it any more.
        if folder.is_dir() {
            fs::remove_dir_all(&folder)?;
        }
        self.run(&["build", "--release", "-o", &folder.to_string_lossy()])?;
        files::copy(&folder.join("bundle.js"), &out.join("ui.js"))?;
        let imported = folder.join("assets");
        if !imported.is_dir() {
            return Ok(Vec::new());
        }
        files::copy_all(&imported, out)?;
        let paths = files::list(&imported)?;
        Ok(paths.iter().map(|path| files::slashes(path)).collect())
    }

    /// Compiles the screens into a package that only the app `host` takes,
    /// signed with a key made for it. Returns the public key the app must
    /// trust.
    ///
    /// Each package has an id of its own. Players keep what an app installed,
    /// by its id, and the game's next version trusts another key: under the
    /// same id it would find the old screens and refuse them.
    pub fn package(&self, host: &str, out: &Path) -> anyhow::Result<String> {
        let keys = self.folder.join("keys");
        if keys.is_dir() {
            fs::remove_dir_all(&keys)?;
        }
        fs::create_dir_all(&keys)?;
        let build = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let id = format!("{}.b{build}", self.id);
        let manifest = self.folder.join("nsh.json");
        let mut project: Value = serde_json::from_str(&fs::read_to_string(&manifest)?)?;
        project["id"] = json!(id);
        project["build"] = json!(build);
        files::write(&manifest, format!("{project:#}\n"))?;

        let at = |name: &str| keys.join(name).to_string_lossy().into_owned();
        self.run(&["keygen", &at("root")])?;
        self.run(&["keygen", &at("release")])?;
        let (root, release, cert) = (at("root.secret"), at("release.pub"), at("release.cert"));
        self.run(&[
            "certify", "--root", &root, "--key", &release, "--apps", &id, "-o", &cert,
        ])?;
        if let Some(folder) = out.parent() {
            fs::create_dir_all(folder)?;
        }
        // `nsh` runs in another folder.
        let package = std::path::absolute(out)?.to_string_lossy().into_owned();
        let secret = at("release.secret");
        self.run(&[
            "publish",
            "--extension",
            "--host",
            host,
            "--api",
            "1.0",
            "--key",
            &secret,
            "--cert",
            &cert,
            "-o",
            &package,
        ])?;
        let public = fs::read_to_string(keys.join("root.pub"))?;
        // Nothing else will ever be signed for this copy of the game.
        fs::remove_dir_all(&keys)?;
        Ok(public.trim().to_owned())
    }

    fn run(&self, arguments: &[&str]) -> anyhow::Result<()> {
        let finished = nsh(arguments, &self.folder)
            .context("the game's own screens need the `nsh` command (https://nsh.dev)")?;
        if !finished.status.success() {
            let said = String::from_utf8_lossy(&finished.stderr);
            anyhow::bail!("`nsh {}` failed:\n{}", arguments[0], said.trim());
        }
        Ok(())
    }
}

fn nsh(arguments: &[&str], folder: &Path) -> io::Result<Finished> {
    beside::nsh().args(arguments).current_dir(folder).output()
}

/// The module that registers the game's screens and functions, and which line
/// registers which module.
fn entry(game: &Game, dir: &Path) -> (String, Vec<(u32, String)>) {
    let mut imports = String::new();
    let mut calls = Vec::new();
    let project = game.project();
    let has = |module: &str| dir.join(module).is_file();
    let mut index = 0;
    let mut import = |what: &dyn Fn(usize) -> String, module: &str| {
        index += 1;
        let path = module
            .strip_suffix(".tsx")
            .or(module.strip_suffix(".ts"))
            .unwrap_or(module);
        imports.push_str(&format!("import {} from \"./{path}\";\n", what(index)));
        index
    };
    for (target, call) in &project.extensions.calls {
        let module = call.module_path();
        // A module that does not exist yet is a warning of the check already.
        if !has(&module) {
            continue;
        }
        let text = match call.kind {
            CallKind::Ui => {
                let n = import(&|n| format!("module{n}"), &module);
                format!("api.screen({target:?}, module{n})")
            }
            CallKind::Logic => {
                let name = target
                    .split_once(':')
                    .map_or(target.as_str(), |(_, name)| name);
                let n = import(&|n| format!("{{ {name} as module{n} }}"), &module);
                format!("api.function({target:?}, module{n})")
            }
        };
        calls.push((text, module));
    }
    for part in UI_PARTS {
        if has(part.file) {
            let n = import(&|n| format!("module{n}"), part.file);
            calls.push((
                format!("api.{}(module{n})", part.name),
                part.file.to_owned(),
            ));
        }
    }
    let mut text =
        String::from("// Written by kuroko.\nimport type { CustomUiApi } from \"kuroko/ui\";\n");
    // An import fails at its own line, a registration at its own.
    let mut registrations = Vec::new();
    let modules: Vec<_> = calls.iter().map(|(_, module)| module.clone()).collect();
    for (line, module) in imports.lines().zip(modules) {
        text.push_str(line);
        text.push('\n');
        registrations.push((line_count(&text), module));
    }
    text.push_str("\nexport default function register(api: CustomUiApi): void {\n");
    for (call, module) in calls {
        text.push_str(&format!("  {call};\n"));
        registrations.push((line_count(&text), module));
    }
    text.push_str("}\n");
    (text, registrations)
}

fn line_count(text: &str) -> u32 {
    text.lines().count().try_into().unwrap_or(u32::MAX)
}

/// Where the player's declarations leave room for the collections of a game.
const COLLECTIONS: &str = "export interface Collections {}\n";

/// The player's declarations as the module `kuroko/ui`, with the records that
/// the game has.
fn types(project: &Project) -> String {
    let types = TYPES.replace("\r\n", "\n");
    let types = types.replace(COLLECTIONS, &collections(project));
    format!("// Written by kuroko.\ndeclare module \"kuroko/ui\" {{\n{types}}}\n")
}

/// What the records of each collection have, for the game's screens.
fn collections(project: &Project) -> String {
    let plain = |field: FieldType| match field {
        FieldType::Bool => "boolean",
        FieldType::Int | FieldType::Float => "number",
        FieldType::Asset => "NamedAsset",
        FieldType::List => "readonly Json[]",
        FieldType::String | FieldType::Character | FieldType::Label | FieldType::Ref => "string",
    };
    let about = |text: &Option<String>, indent: &str| {
        let text = text.as_ref().map(|text| text.replace("*/", "* /"));
        let text = text.map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
        text.map_or_else(String::new, |text| format!("{indent}/** {text} */\n"))
    };
    let mut written = String::from("export interface Collections {\n");
    for (name, collection) in &project.collections {
        let spec = &collection.spec;
        written += &about(&spec.name, "  ");
        written += &format!("  {name:?}: {{\n    readonly id: string;\n");
        for (name, field) in &spec.fields {
            let editor = field.editor.as_ref();
            written += &about(&editor.and_then(|editor| editor.label.clone()), "    ");
            let is = match &field.items {
                Some(items) => format!("readonly {}[]", plain(items.field_type)),
                None => plain(field.field_type).to_owned(),
            };
            let optional = if field.optional { "?" } else { "" };
            written += &format!("    readonly {name:?}{optional}: {is};\n");
        }
        written += "  };\n";
    }
    written + "}\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_leaves_room_for_the_collections() {
        assert_eq!(TYPES.replace("\r\n", "\n").matches(COLLECTIONS).count(), 1);
    }
}
