//! Runs the program as a person or an agent does.

mod export;
mod i18n;
mod model;
mod psd;
mod release;
mod render;
mod sample;
mod skill;

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

/// What a run printed and how it ended.
pub(crate) struct Run {
    pub(crate) code: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl Run {
    pub(crate) fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|error| panic!("{error}\n{}\n{}", self.stdout, self.stderr))
    }
}

/// Runs `kuroko` in `dir`, without any other tool in reach.
pub(crate) fn kuroko(dir: &Path, arguments: &[&str]) -> Run {
    run(command(dir).args(arguments))
}

pub(crate) fn command(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kuroko"));
    command
        .current_dir(dir)
        .env("PATH", "")
        .env_remove("KUROKO_NSH")
        .env_remove("KUROKO_PLAYERS");
    command
}

/// The same with the `nsh` command that this computer has.
pub(crate) fn with_nsh(dir: &Path) -> Command {
    let mut command = command(dir);
    for name in ["PATH", "KUROKO_NSH"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

pub(crate) fn run(command: &mut Command) -> Run {
    let output = command.output().expect("the program starts");
    Run {
        code: output.status.code().expect("the program ends by itself"),
        stdout: String::from_utf8(output.stdout).expect("stdout is UTF-8"),
        stderr: String::from_utf8(output.stderr).expect("stderr is UTF-8"),
    }
}

/// A folder with the starter game in `game/`.
pub(crate) fn starter() -> TempDir {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let made = kuroko(dir.path(), &["init", "game"]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    dir
}

const SCENE: &str = "game/scenes/ch02_dusk.scene.md";

#[test]
fn a_new_game_is_sound() {
    let dir = starter();
    let check = kuroko(dir.path(), &["check", "game", "--json"]);
    let report = check.json();
    assert_eq!(check.code, 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["errors"], 0);
    assert_eq!(report["ui"]["status"], "skipped");

    let sweep = kuroko(dir.path(), &["playtest", "game", "--sweep", "--json"]);
    let report = sweep.json();
    assert_eq!(sweep.code, 0);
    assert_eq!(report["endings_reached"], report["endings_total"]);
    assert_eq!(report["endings_total"], 2);
}

#[test]
fn an_empty_game_is_sound_too() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let made = kuroko(
        dir.path(),
        &["init", "game", "--empty", "--title", "Sea", "--json"],
    )
    .json();
    assert_eq!(made["title"], "Sea");
    assert_eq!(made["id"], "com.example.game");
    let report = kuroko(dir.path(), &["check", "game", "--json"]).json();
    assert_eq!(report["diagnostics"], serde_json::json!([]));
    assert_eq!(report["unresolved_assets"], serde_json::json!([]));
    let sweep = kuroko(dir.path(), &["playtest", "game", "--sweep", "--json"]).json();
    assert_eq!(sweep["endings_total"], 1);
}

#[test]
fn a_new_game_has_an_id_of_its_own() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    kuroko(dir.path(), &["init", "My Game 2"]);
    let title = [
        "init",
        "other",
        "--title",
        "A \"quoted\" title",
        "--id",
        "org.example.other",
    ];
    let made = kuroko(dir.path(), &[&title[..], &["--json"]].concat()).json();
    let manifest = |game: &str| -> Value {
        let text =
            fs::read_to_string(dir.path().join(game).join("kuroko.json")).expect("it exists");
        serde_json::from_str(&text).expect("it is JSON")
    };
    assert_eq!(manifest("My Game 2")["id"], "com.example.my-game-2");
    assert_eq!(manifest("other")["id"], "org.example.other");
    assert_eq!(manifest("other")["title"], "A \"quoted\" title");
    assert_eq!(made["title"], "A \"quoted\" title");
}

#[test]
fn init_leaves_a_folder_with_files_alone() {
    let dir = starter();
    let again = kuroko(dir.path(), &["init", "game", "--json"]);
    assert_eq!(again.code, 2);
    assert_eq!(again.json()["ok"], false);
}

#[test]
fn a_problem_has_its_place_and_fails() {
    let dir = starter();
    let file = dir.path().join(SCENE);
    let scene = fs::read_to_string(&file)
        .expect("the scene")
        .replace("@jump #lamp", "@jump #lump");
    fs::write(&file, scene).expect("the scene can be written");
    let check = kuroko(dir.path(), &["check", "game", "--json"]);
    let report = check.json();
    assert_eq!(check.code, 1);
    let found = report["diagnostics"].as_array().expect("a list");
    let found = found
        .iter()
        .find(|found| found["code"] == "KRK-E003")
        .expect("the jump");
    assert_eq!(found["file"], "scenes/ch02_dusk.scene.md");
    assert!(found["line"].as_u64() > Some(1) && found["col"].as_u64() > Some(1));

    for command in [&["graph", "game"][..], &["playtest", "game"]] {
        assert_eq!(kuroko(dir.path(), command).code, 1, "{command:?}");
    }
}

#[test]
fn a_route_is_played_to_its_ending() {
    let dir = starter();
    let route = kuroko(
        dir.path(),
        &["playtest", "game", "--route", "1,1", "--json"],
    );
    let report = route.json();
    assert_eq!(route.code, 0);
    assert_eq!(report["ending"]["id"], "train");
    assert_eq!(report["vars"]["affection.rin"], 1);

    let short = kuroko(dir.path(), &["playtest", "game", "--route", "0"]);
    assert_eq!(short.code, 1, "a menu without an answer is no ending");
}

#[test]
fn an_ending_behind_a_result_is_found_and_played() {
    let dir = starter();
    let write = |file: &str, text: &str| {
        fs::write(dir.path().join("game").join(file), text).expect("written");
    };
    write(
        "ui/extensions.json",
        r#"{ "calls": { "logic:duel": { "kind": "logic", "module": "./duel.ts",
            "returns_schema": { "type": "bool" }, "mock_return": false } } }"#,
    );
    write(
        "scenes/ch01_post_office.scene.md",
        "## start\n@call logic:duel() -> read_letter\n@if read_letter\n@ending won \"Won\"\n@endif\n@ending lost \"Lost\"\n",
    );
    let sweep = kuroko(dir.path(), &["playtest", "game"]);
    let way = "won \"Won\": reached by --route --returns '[true]'";
    assert!(sweep.stdout.contains(way), "{}", sweep.stdout);
    let route = ["playtest", "game", "--route", "--returns", "[true]"];
    let played = kuroko(dir.path(), &route);
    assert_eq!(played.code, 0, "{}", played.stdout);
    assert!(
        played.stdout.contains("logic:duel -> true"),
        "{}",
        played.stdout
    );
    let route = [&route[..], &["--json"]].concat();
    assert_eq!(kuroko(dir.path(), &route).json()["ending"]["id"], "won");
    // Results go with a route, as a list.
    for wrong in [
        &["--returns", "[true]"][..],
        &["--route", "--returns", "yes"],
    ] {
        let run = kuroko(dir.path(), &[&["playtest", "game"], wrong].concat());
        assert_eq!(run.code, 2, "{wrong:?}: {}", run.stdout);
    }
}

#[test]
fn freezing_ids_twice_changes_nothing() {
    let dir = starter();
    let first = kuroko(dir.path(), &["freeze-ids", "game", "--json"]).json();
    assert!(first["added"].as_u64() > Some(30), "{first}");
    let frozen = fs::read_to_string(dir.path().join(SCENE)).expect("the scene");
    assert!(frozen.contains("<!-- @id ch02_dusk_001 -->"));
    let second = kuroko(dir.path(), &["freeze-ids", "game", "--json"]).json();
    assert_eq!(second["added"], 0);
    assert_eq!(
        fs::read_to_string(dir.path().join(SCENE)).expect("the scene"),
        frozen
    );
    assert_eq!(kuroko(dir.path(), &["check", "game"]).code, 0);
}

#[test]
fn json_is_the_same_every_time() {
    let dir = starter();
    for command in [
        &["check", "game", "--json"][..],
        &["graph", "game", "--json"],
        &["playtest", "game", "--json"],
    ] {
        let first = kuroko(dir.path(), command).stdout;
        assert_eq!(first, kuroko(dir.path(), command).stdout, "{command:?}");
    }
}

#[test]
fn a_folder_without_a_game_is_an_error_of_use() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    for command in ["check", "graph", "playtest", "freeze-ids"] {
        let run = kuroko(dir.path(), &[command, "--json"]);
        assert_eq!(run.code, 2, "{command}");
        assert_eq!(run.json()["ok"], false);
    }
    assert_eq!(kuroko(dir.path(), &["dance"]).code, 2);
}
