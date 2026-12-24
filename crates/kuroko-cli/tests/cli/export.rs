//! Exports from stand-ins for the packaged players.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::{Run, command, run, starter};

pub(crate) fn put(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    fs::write(path, content).expect("the file");
}

/// Folders laid out as `nsh package` leaves them.
pub(crate) fn players(folder: &Path) {
    put(
        &folder.join("web/index.html"),
        r#"<title>Kuroko Player</title><script type="application/json" id="nsh-app">{"assets":{},"fonts":[]}</script>"#,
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
    put(
        &folder.join("linux/app.kuroko.player.desktop"),
        "[Desktop Entry]\nType=Application\nName=Kuroko Player\nExec=kuroko-player\n\
         StartupWMClass=app.kuroko.player\nTerminal=false\n",
    );
}

pub(crate) fn export(dir: &Path, target: &str, out: &str) -> Run {
    // The starter's own screen needs `nsh`; its storyboard does without.
    fs::remove_file(dir.join("game/ui/NameInput.tsx")).ok();
    let players_folder = dir.join("players");
    players(&players_folder);
    run(command(dir)
        .env("KUROKO_PLAYERS", players_folder)
        .args(["export", "game", "--target", target, "--out", out, "--json"]))
}

pub(crate) fn json(path: &Path) -> Value {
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

#[test]
fn an_export_has_the_games_icon() {
    let dir = starter();
    let manifest = dir.path().join("game/kuroko.json");
    let mut game = json(&manifest);
    game["icon"] = "assets/icon.png".into();
    put(&manifest, &game.to_string());
    let icon = dir.path().join("game/assets/icon.png");
    fs::copy(dir.path().join("game").join("assets/bg/title.png"), &icon).expect("a picture");

    let done = export(dir.path(), "web", "web");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    let out = dir.path().join("web");
    let page = fs::read_to_string(out.join("index.html")).expect("a page");
    assert!(
        page.contains(r#"sizes="32x32" href="icons/32.png""#),
        "{page}"
    );
    assert!(page.contains(r#"<link rel="apple-touch-icon" href="icons/180.png">"#));
    let install = json(&out.join("manifest.webmanifest"));
    assert_eq!(install["icons"][1]["src"], "icons/512.png");
    assert!(out.join("icons/512.png").is_file());

    assert_eq!(export(dir.path(), "linux", "linux").code, 0);
    let out = dir.path().join("linux");
    assert!(out.join("com.example.game.png").is_file());
    let entry = fs::read_to_string(out.join("com.example.game.desktop")).expect("an entry");
    assert_eq!(
        entry,
        "[Desktop Entry]\nType=Application\nTerminal=false\n\
         Name=The Last Lamp on Lantern Hill\nExec=\"The Last Lamp on Lantern Hill\"\n\
         StartupWMClass=com.example.game\nIcon=com.example.game\n"
    );
    assert!(!out.join("app.kuroko.player.desktop").exists());

    let mac = dir.path().join("players/macos/Contents");
    put(
        &mac.join("Info.plist"),
        "<plist><dict>\n<key>CFBundleName</key><string>Kuroko Player</string>\n</dict></plist>",
    );
    put(
        &mac.join("Resources/nsh/app.json"),
        r#"{"name":"Kuroko Player"}"#,
    );
    assert_eq!(export(dir.path(), "macos", "macos").code, 0);
    let app = dir
        .path()
        .join("macos/The Last Lamp on Lantern Hill.app/Contents");
    let plist = fs::read_to_string(app.join("Info.plist")).expect("a plist");
    assert!(
        plist.contains("<key>CFBundleIconFile</key>\n<string>AppIcon</string>"),
        "{plist}"
    );
    assert!(app.join("Resources/AppIcon.icns").is_file());

    // One that nobody drew yet is a warning, and the player keeps its own.
    fs::remove_file(icon).expect("it goes");
    let done = export(dir.path(), "web", "web");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    assert!(!dir.path().join("web/icons").exists());
}

/// Asks for `settings` in the game's `export`.
pub(crate) fn asks(dir: &Path, settings: Value) {
    let manifest = dir.join("game/kuroko.json");
    let mut game = json(&manifest);
    game["export"] = settings;
    put(&manifest, &game.to_string());
}

#[test]
fn an_export_leaves_out_what_nothing_uses() {
    let dir = starter();
    let assets = dir.path().join("game/assets");
    for file in [
        "bg/draft.png",
        "audio/se/old.ogg",
        "extra/a.png",
        "extra/b.txt",
    ] {
        put(&assets.join(file), "a draft");
    }
    let done = export(dir.path(), "web", "dist");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    let report = done.json();
    let left_out = &report["left_out"];
    let expected = [
        "assets/audio/se/old.ogg",
        "assets/bg/draft.png",
        "assets/extra/a.png",
        "assets/extra/b.txt",
    ];
    assert_eq!(*left_out, serde_json::json!(expected));
    let game = dir.path().join("dist/game");
    let bundle = json(&game.join("game.json"));
    let listed = bundle["assets"].as_array().expect("a list").clone();
    for file in expected {
        assert!(!game.join(file).exists(), "{file}");
        assert!(!listed.contains(&file.into()), "{file}");
    }
    // Every file it names is there, and every one it weighed.
    let mut files = 0;
    for file in &listed {
        let file = file.as_str().expect("a path");
        if file.starts_with("assets/") {
            assert!(game.join(file).is_file(), "{file}");
            files += 1;
        }
    }
    let kinds = report["assets"].as_array().expect("a list");
    let weighed: u64 = kinds.iter().filter_map(|kind| kind["files"].as_u64()).sum();
    assert_eq!(weighed, files);
    assert!(
        kinds
            .iter()
            .any(|kind| kind["kind"] == "voice" || kind["kind"] == "bg")
    );

    asks(
        dir.path(),
        serde_json::json!({ "keep": ["assets/extra/*"] }),
    );
    let done = export(dir.path(), "web", "dist");
    assert_eq!(done.json()["left_out"], serde_json::json!(expected[..2]));
    assert!(game.join("assets/extra/b.txt").is_file());
    let kinds = &done.json()["assets"];
    let last = kinds
        .as_array()
        .and_then(|kinds| kinds.last())
        .expect("one");
    assert_eq!(
        (&last["kind"], &last["files"]),
        (&"other".into(), &2.into())
    );
}

/// Every picture of an export is what it is in the project.
#[test]
fn smaller_exports_show_the_same() {
    let dir = starter();
    asks(
        dir.path(),
        serde_json::json!({ "webp": true, "pack": true }),
    );
    let done = export(dir.path(), "windows", "dist");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    let report = done.json();
    let sum = |what: &str| -> u64 {
        let kinds = report["assets"].as_array().expect("a list");
        kinds.iter().filter_map(|kind| kind[what].as_u64()).sum()
    };
    assert!(sum("bytes") < sum("before"), "{report}");

    let out = dir.path().join("dist/game");
    assert!(out.join("assets.pack").is_file() && !out.join("assets").exists());
    let game = kuroko_runtime::Game::from_folder(&out).expect("a game");
    let files = game.files.clone().expect("its files");
    let bundle = json(&out.join("game.json"));
    let mut pictures = 0;
    for file in bundle["assets"].as_array().expect("a list") {
        let file = file.as_str().expect("a path");
        if !file.starts_with("assets/") {
            continue;
        }
        let shipped = files.read(file).expect("it is there");
        let original = fs::read(dir.path().join("game").join(file)).expect("it is there");
        if file.ends_with(".png") {
            let read = |bytes: &[u8]| image::load_from_memory(bytes).expect("a picture");
            assert_eq!(
                read(&shipped).to_rgba8(),
                read(&original).to_rgba8(),
                "{file}"
            );
            pictures += 1;
        } else {
            assert!(shipped == original, "{file}");
        }
    }
    assert!(pictures > 0);
    // For a browser they stay files of their own.
    let done = export(dir.path(), "web", "web");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    let web = dir.path().join("web/game");
    assert!(!web.join("assets.pack").exists() && web.join("assets").is_dir());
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

/// The web player finds the pictures that the game's own screens import, and
/// not those that they imported once.
#[test]
#[ignore = "needs the `nsh` command"]
fn a_web_export_has_what_the_screens_import() {
    let dir = starter();
    let players_folder = dir.path().join("players");
    players(&players_folder);
    let ui = dir.path().join("game/ui");
    for picture in ["before", "map"] {
        fs::copy(
            dir.path().join("game/assets/bg/hill.png"),
            ui.join(format!("{picture}.png")),
        )
        .expect("a picture");
        let screen = format!(
            r#"import {{ Image }} from "nsh";
import picture from "./{picture}.png";
export default function NameInput() {{
  return <Image src={{picture}} />;
}}
"#
        );
        put(&ui.join("NameInput.tsx"), &screen);
        let done = run(command(dir.path())
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("KUROKO_PLAYERS", &players_folder)
            .args(["export", "game", "--target", "web", "--out", "dist"]));
        assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    }
    let out = dir.path().join("dist");
    let code = fs::read_to_string(out.join("game/ui.js")).expect("the screens");
    assert!(code.contains("asset:/ui/map.png"), "{code}");
    assert!(out.join("game/ui/map.png").is_file());
    assert!(!out.join("game/ui/before.png").exists());
    let page = fs::read_to_string(out.join("index.html")).expect("a page");
    let listed = r#""assets":{"ui/map.png":"game/ui/map.png"}"#;
    assert!(page.contains(listed), "{page}");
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

/// Everything in a folder, by name.
fn content(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(content(&path));
        } else {
            let name = path.display().to_string();
            found.push((name, fs::read(&path).expect("a file")));
        }
    }
    found.sort();
    found
}

#[test]
fn an_export_that_fails_leaves_the_earlier_one() {
    let dir = starter();
    let out = dir.path().join("dist");
    assert_eq!(export(dir.path(), "web", "dist").code, 0);
    put(&out.join("game/notes.txt"), "from the last time");
    let before = content(&out);

    // There is no player for it.
    fs::remove_dir_all(dir.path().join("players")).expect("removed");
    let players = dir.path().join("players");
    let again = |target: &str, out: &str| {
        run(command(dir.path())
            .env("KUROKO_PLAYERS", &players)
            .args(["export", "game", "--target", target, "--out", out]))
    };
    let elsewhere = ["macos", "linux", "windows"].map(|target| (target, "dist"));
    for (target, out) in elsewhere {
        if target != std::env::consts::OS {
            assert_eq!(again(target, out).code, 2, "{target}");
        }
    }
    assert_eq!(content(&out), before);

    // There is one, but it is not whole: this shows only half way through.
    put(&players.join("web/nsh.js"), "//");
    let broken = again("web", "dist");
    assert_eq!(broken.code, 2);
    assert!(broken.stderr.contains("index.html"), "{}", broken.stderr);
    assert_eq!(content(&out), before);
    assert_eq!(again("web", "new").code, 2);
    assert!(!dir.path().join("new").exists(), "nothing was made");
}

#[test]
fn an_export_that_was_cut_off_can_be_made_again() {
    let dir = starter();
    let out = dir.path().join("dist");
    put(&out.join(".kuroko-export/new/index.html"), "half");
    assert_eq!(export(dir.path(), "web", "dist").code, 0);
    assert!(!out.join(".kuroko-export").exists());
    assert!(out.join("index.html").is_file());
    // An empty folder is taken as it is, and stays when nothing comes of it.
    fs::create_dir(dir.path().join("empty")).expect("a folder");
    fs::remove_file(dir.path().join("players/web/index.html")).expect("removed");
    let players = dir.path().join("players");
    let failed = run(command(dir.path())
        .env("KUROKO_PLAYERS", players)
        .args(["export", "game", "--target", "web", "--out", "empty"]));
    assert_eq!(failed.code, 2);
    assert!(content(&dir.path().join("empty")).is_empty());
}
