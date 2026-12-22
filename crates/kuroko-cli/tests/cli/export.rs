//! Exports from stand-ins for the packaged players.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::{Run, command, run, starter};

fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    fs::write(path, content).expect("the file");
}

/// Folders laid out as `nsh package` leaves them.
fn players(folder: &Path) {
    put(
        &folder.join("web/index.html"),
        "<title>Kuroko Player</title><script src=nsh.js></script>",
    );
    put(&folder.join("web/index.html.br"), "the page, compressed");
    put(&folder.join("web/nsh.js"), "//");
    put(&folder.join("web/nsh.js.br"), "//, compressed");
    put(
        &folder.join("web/manifest.webmanifest"),
        r#"{"id":"app.kuroko.player","name":"Kuroko Player","short_name":"Kuroko Player"}"#,
    );
    let app = r#"{"name":"Kuroko Player","id":"app.kuroko.player","version":"0.1.0","kept":1}"#;
    put(&folder.join("windows/Kuroko Player.exe"), "exe");
    put(&folder.join("windows/nsh/app.json"), app);
    let updater = r#"{"build":1,"extensions":{"api":"1.0","roots":["AgAA"]},"id":"app.kuroko.player","name":"Kuroko Player","version":"0.1.0"}"#;
    put(&folder.join("windows/nsh/assets/nsh-updater.json"), updater);
    put(&folder.join("linux/kuroko-player"), "elf");
    put(&folder.join("linux/nsh/app.json"), app);
}

fn export(dir: &Path, target: &str, out: &str) -> Run {
    // The starter's own screen needs `nsh`; its storyboard does without.
    fs::remove_file(dir.join("game/ui/NameInput.tsx")).ok();
    let players_folder = dir.join("players");
    players(&players_folder);
    run(command(dir)
        .env("KUROKO_PLAYERS", players_folder)
        .args(["export", "game", "--target", target, "--out", out, "--json"]))
}

fn json(path: &Path) -> Value {
    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_str(&text).expect("it is JSON")
}

#[test]
fn a_web_export_is_the_player_and_the_game() {
    let dir = starter();
    let done = export(dir.path(), "web", "dist");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    let out = dir.path().join("dist");
    let page = fs::read_to_string(out.join("index.html")).expect("a page");
    assert!(page.contains("<title>The Last Lamp on Lantern Hill</title>"));
    let install = json(&out.join("manifest.webmanifest"));
    assert_eq!(install["name"], "The Last Lamp on Lantern Hill");
    assert_eq!(install["id"], "com.example.game");
    // Only what is still true keeps its compressed copy.
    assert!(!out.join("index.html.br").exists());
    assert!(out.join("nsh.js.br").is_file());
    let shown = done.json()["out"].as_str().unwrap_or_default().to_owned();
    assert!(!shown.contains('\\') && !shown.contains("//"), "{shown}");
    let bundle = json(&out.join("game/game.json"));
    assert!(bundle["files"]["scenes/ch02_dusk.scene.md"].is_string());
    assert!(out.join("game/assets/audio/bgm/evening.ogg").is_file());
    assert!(!out.join("game/ui.js").exists());
    assert_eq!(done.json()["entry"], "index.html");
}

#[test]
fn a_program_gets_the_games_name_and_id() {
    let dir = starter();
    for (target, program) in [
        ("windows", "The Last Lamp on Lantern Hill.exe"),
        ("linux", "The Last Lamp on Lantern Hill"),
    ] {
        let done = export(dir.path(), target, target);
        assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
        let out = dir.path().join(target);
        assert!(out.join(program).is_file(), "{program}");
        let app = json(&out.join("nsh/app.json"));
        assert_eq!(app["id"], "com.example.game");
        assert_eq!(app["name"], "The Last Lamp on Lantern Hill");
        assert_eq!(app["kept"], 1);
        assert!(out.join("game/game.json").is_file());
        // Without screens of its own it runs no extensions.
        assert!(!out.join("nsh/assets/nsh-updater.json").exists());
    }
}

/// The game's own screens, signed for the game and trusted by it alone.
#[test]
#[ignore = "needs the `nsh` command"]
fn a_programs_screens_are_signed_for_the_game() {
    let dir = starter();
    let players_folder = dir.path().join("players");
    players(&players_folder);
    let mut keys = Vec::new();
    for out in ["first", "second"] {
        let done = run(command(dir.path())
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("KUROKO_PLAYERS", &players_folder)
            .args(["export", "game", "--target", "windows", "--out", out]));
        assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
        let assets = dir.path().join(out).join("nsh/assets");
        let updater = json(&assets.join("nsh-updater.json"));
        assert_eq!(updater["id"], "com.example.game");
        let root = updater["extensions"]["roots"][0].as_str().expect("a key");
        put(&dir.path().join("root.pub"), root);
        let verified = std::process::Command::new("nsh")
            .args(["verify", "--root", "root.pub"])
            .arg(assets.join("extensions/ui.nshpkg"))
            .current_dir(dir.path())
            .output()
            .expect("nsh runs");
        let said = String::from_utf8_lossy(&verified.stdout).into_owned()
            + &String::from_utf8_lossy(&verified.stderr);
        assert!(verified.status.success(), "{said}");
        assert!(said.contains("com.example.game"), "{said}");
        keys.push(root.to_owned());
        // The id is the second the export was made in.
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    assert_ne!(keys[0], keys[1]);
}

#[test]
fn an_export_replaces_only_an_export() {
    let dir = starter();
    assert_eq!(export(dir.path(), "web", "dist").code, 0);
    put(&dir.path().join("dist/stale.txt"), "old");
    assert_eq!(export(dir.path(), "web", "dist").code, 0);
    assert!(!dir.path().join("dist/stale.txt").exists());

    put(&dir.path().join("mine/notes.txt"), "keep");
    let refused = export(dir.path(), "web", "mine");
    assert_eq!(refused.code, 2);
    assert!(dir.path().join("mine/notes.txt").is_file());
}

#[test]
fn a_broken_game_is_not_exported() {
    let dir = starter();
    let scene = dir.path().join("game/scenes/ch02_dusk.scene.md");
    let text = fs::read_to_string(&scene).expect("the scene");
    fs::write(&scene, text.replace("@jump #train", "@jump #nowhere")).expect("the scene");
    let refused = export(dir.path(), "web", "dist");
    assert_eq!(refused.code, 1);
    assert_eq!(refused.json()["ok"], false);
    assert!(!dir.path().join("dist").exists());
}

#[test]
fn a_target_without_a_player_says_where_it_looked() {
    let dir = starter();
    let missing = export(dir.path(), "macos", "dist");
    // On a Mac the checkout would build one, which needs `nsh`.
    assert_eq!(missing.code, 2);
    assert!(!dir.path().join("dist/game").exists());
}
