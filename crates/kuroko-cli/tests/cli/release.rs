//! Packs and releases, from stand-ins for the packaged players.

use std::{
    fs,
    path::{Path, PathBuf},
};

use kuroko_runtime::{Game, Player};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::{
    Run, command,
    export::{export, json as read, players, put},
    run, starter,
};

/// The starter with a key, exported as version 1.0.0 for Windows.
struct Shipped {
    dir: TempDir,
}

impl Shipped {
    fn new(updates: Value) -> Self {
        let dir = starter();
        let shipped = Self { dir };
        let made = shipped.kuroko(&["keys", "keys/game"]);
        assert_eq!(made.code, 0, "{}", made.stdout);
        shipped.change(|game| {
            game["version"] = "1.0.0".into();
            game["updates"] = updates;
            game["updates"]["public_key"] = made.json()["public_key"].clone();
        });
        let done = export(shipped.path(), "windows", "first");
        assert_eq!(done.code, 0, "{}", done.stdout);
        shipped
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn change(&self, change: impl FnOnce(&mut Value)) {
        let manifest = self.path().join("game/kuroko.json");
        let mut game = read(&manifest);
        change(&mut game);
        put(&manifest, &game.to_string());
    }

    fn replace(&self, file: &str, from: &str, to: &str) {
        let file = self.path().join("game").join(file);
        let text = fs::read_to_string(&file).expect("text");
        assert!(text.contains(from), "{from}");
        put(&file, &text.replace(from, to));
    }

    fn kuroko(&self, args: &[&str]) -> Run {
        run(command(self.path())
            .env("KUROKO_PLAYERS", self.path().join("players"))
            .args(args)
            .arg("--json"))
    }

    fn pack(&self, more: &[&str]) -> Run {
        let base = ["export", "game", "--patch-from", "first", "--key"];
        let mut args = base.to_vec();
        args.extend(["keys/game.secret", "--out", "first/packs/one"]);
        args.extend(more);
        self.kuroko(&args)
    }

    fn game(&self) -> Game {
        Game::open(&self.path().join("first/game"), None).expect("a game")
    }
}

const SCENE: &str = "scenes/ch02_dusk.scene.md";

#[test]
fn a_patch_has_only_what_changed() {
    let shipped = Shipped::new(json!({}));
    let early = shipped.pack(&[]);
    assert_eq!(early.code, 2);
    let error = early.json()["error"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(error.contains("a higher version"), "{error}");

    shipped.change(|game| {
        game["version"] = "1.1.0".into();
        game["title"] = "The Next to Last Lamp".into();
    });
    shipped.replace(SCENE, "lamp", "lantern");
    let game = shipped.path().join("game");
    fs::copy(
        game.join("assets/bg/title.png"),
        game.join("assets/bg/hill.png"),
    )
    .expect("copied");
    fs::remove_file(game.join("assets/audio/bgm/title.ogg")).ok();
    let done = shipped.pack(&[]);
    assert_eq!(done.code, 0, "{}", done.stdout);
    let report = done.json();
    assert_eq!(report["texts"], json!(["kuroko.json", SCENE]));
    let pack = &report["pack"];
    assert_eq!(pack["makes"], "1.1.0");
    assert_eq!(pack["fits"], "=1.0.0");
    let weighed = report["assets"].as_array().expect("a list");
    assert_eq!(weighed.len(), 1, "{report}");
    assert_eq!(
        (&weighed[0]["kind"], &weighed[0]["files"]),
        (&"bg".into(), &1.into())
    );

    // The export with the pack is the game as it is now.
    let patched = shipped.game();
    let info = patched.info();
    assert_eq!(info.packs[0].problem, None);
    assert_eq!(
        (&*info.version, &*info.title),
        ("1.1.0", "The Next to Last Lamp")
    );
    let done = export(shipped.path(), "windows", "second");
    assert_eq!(done.code, 0, "{}", done.stdout);
    let whole = Game::open(&shipped.path().join("second/game"), None).expect("a game");
    let texts = |game: &Game| -> Vec<String> {
        let scenes = game.story.project().scenes();
        scenes.map(|scene| scene.source.clone()).collect()
    };
    assert_eq!(texts(&patched), texts(&whole));
    let bundle = read(&shipped.path().join("second/game/game.json"));
    let [patched, whole] = [patched, whole].map(|game| game.files.expect("its files"));
    for file in bundle["assets"].as_array().expect("a list") {
        let file = file.as_str().expect("a path");
        if file.starts_with("assets/") {
            let [one, other] = [&patched, &whole].map(|files| files.read(file).expect("it"));
            assert!(one == other, "{file}");
        }
    }
}

#[test]
fn extra_content_leaves_the_version() {
    let shipped = Shipped::new(json!({}));
    shipped.change(|game| {
        game["version"] = "1.0.1".into();
        game["variables"]["shells"] = json!({ "type": "int", "default": 0 });
    });
    put(
        &shipped.path().join("game/scenes/beach.scene.md"),
        "---\nid: beach\n---\n\n## start\nThe sea.\n\n@set shells += 1\n@ending beach \"Sun\"\n",
    );
    let done = shipped.pack(&["--extra", "beach", "--title", "At the Beach"]);
    assert_eq!(done.code, 0, "{}", done.stdout);
    let pack = &done.json()["pack"];
    assert_eq!(
        (&pack["fits"], &pack["makes"]),
        (&"^1.0.0".into(), &Value::Null)
    );
    let game = shipped.game();
    let info = game.info();
    assert_eq!(
        (&*info.version, &*info.packs[0].title),
        ("1.0.0", "At the Beach")
    );
    assert_eq!(info.packs[0].problem, None);
    let mut player = Player::new(game);
    player.start().expect("it plays");
    assert!(
        player
            .vm()
            .variables()
            .iter()
            .any(|(name, _)| name == "shells")
    );

    let wrong = shipped.pack(&["--extra", "the beach"]);
    assert_eq!(wrong.code, 2);
    let wrong = shipped.pack(&["--extra", "beach", "--fits", "^2"]);
    assert!(wrong.stdout.contains("leaves out"), "{}", wrong.stdout);
}

#[test]
fn a_pack_needs_the_games_key_and_program() {
    let shipped = Shipped::new(json!({}));
    shipped.change(|game| game["version"] = "1.1.0".into());
    let error = |run: Run| {
        assert_eq!(run.code, 2, "{}", run.stdout);
        run.json()["error"].as_str().unwrap_or_default().to_owned()
    };
    // The program has the screens in it.
    put(
        &shipped.path().join("game/ui/NameInput.tsx"),
        "export default 1;",
    );
    let said = error(shipped.pack(&[]));
    assert!(said.contains("the game's own screens"), "{said}");
    fs::remove_file(shipped.path().join("game/ui/NameInput.tsx")).expect("it goes");

    assert_eq!(shipped.kuroko(&["keys", "keys/other"]).code, 0);
    let other = |from: &str| {
        let args = [
            "export",
            "game",
            "--patch-from",
            from,
            "--out",
            "pack",
            "--key",
        ];
        let mut args = args.to_vec();
        args.push("keys/other.secret");
        error(shipped.kuroko(&args))
    };
    let said = other("first");
    assert!(said.contains("another key"), "{said}");
    let said = other("game");
    assert!(said.contains("is no export"), "{said}");
    assert!(!shipped.path().join("pack").exists());
    let inside = error(shipped.kuroko(&["keys", "game/key"]));
    assert!(inside.contains("is a game"), "{inside}");
}

/// The files of a release folder.
fn released(folder: &Path) -> Vec<String> {
    let names = fs::read_dir(folder).expect("a folder");
    let mut names: Vec<_> = names
        .map(|entry| {
            entry
                .expect("one")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn a_release_tells_players_and_patches_them() {
    let shipped = Shipped::new(json!({ "github": "someone/lamp" }));
    players(&shipped.path().join("players"));
    let updater = shipped.path().join("first/nsh/assets/nsh-updater.json");
    let config = read(&updater);
    assert_eq!(config["github"], "someone/lamp");
    assert_eq!(
        (&config["id"], &config["version"]),
        (&"com.example.game".into(), &"1.0.0".into())
    );
    assert!(config["publicKey"].is_string() && config["extensions"].is_null());

    let release = |more: &[&str]| {
        let mut args = vec!["release", "game", "--out", "release"];
        args.extend(more);
        shipped.kuroko(&args)
    };
    let all = ["--target", "windows,linux,web", "--key", "keys/game.secret"];
    let unsigned = release(&all[..2]);
    assert!(
        unsigned.stdout.contains("name the key"),
        "{}",
        unsigned.stdout
    );
    let done = release(&all);
    assert_eq!(done.code, 0, "{}", done.stdout);
    let folder = shipped.path().join("release");
    let name = "The-Last-Lamp-on-Lantern-Hill";
    let first = [
        format!("{name}-1.0.0-linux-x86_64.tar.gz"),
        format!("{name}-1.0.0-web.zip"),
        format!("{name}-1.0.0-windows-x86_64.zip"),
    ];
    assert_eq!(released(&folder)[..3], first);
    assert_eq!(released(&folder)[3..], ["latest.json", "latest.json.sig"]);

    shipped.change(|game| game["version"] = "1.1.0".into());
    shipped.replace(SCENE, "lamp", "lantern");
    put(&shipped.path().join("news.md"), "More lanterns.");
    let mut more = all.to_vec();
    more.extend(["--notes", "news.md"]);
    let done = release(&more);
    assert_eq!(done.code, 0, "{}", done.stdout);
    let latest = read(&folder.join("latest.json"));
    assert_eq!(
        (&latest["version"], &latest["notes"]),
        (&"1.1.0".into(), &"More lanterns.".into())
    );
    assert!(latest["platforms"]["web"].is_null());
    for system in ["windows-x86_64", "linux-x86_64"] {
        let asset = &latest["platforms"][system];
        let url = asset["url"].as_str().expect("an address");
        let start = "https://github.com/someone/lamp/releases/download/v1.1.0/";
        let file = url.strip_prefix(start).expect("beside the others");
        let size = fs::metadata(folder.join(file)).expect("a file").len();
        assert_eq!(asset["size"], size);
        // Only a text changed, and the patch has little more than that.
        let patch = &asset["deltas"][0];
        assert_eq!(patch["from"], "1.0.0");
        assert!(
            patch["size"].as_u64().expect("a size") * 5 < size,
            "{asset}"
        );
    }

    // An installed game takes it, as the updater does it.
    #[cfg(windows)]
    install(&folder, name, &latest);
}

/// Takes the update from 1.0.0 to 1.1.0 like an installed game.
#[cfg(windows)]
fn install(folder: &Path, name: &str, latest: &Value) {
    use nsh_updater::{delta, install::Installation};

    let place = tempfile::tempdir().expect("a folder");
    let unzip = |version: &str, into: &str| -> PathBuf {
        let archive = folder.join(format!("{name}-{version}-windows-x86_64.zip"));
        let into = place.path().join(into);
        let file = fs::File::open(archive).expect("an archive");
        zip::ZipArchive::new(file)
            .expect("a ZIP")
            .extract(&into)
            .expect("unpacked");
        into.join("The Last Lamp on Lantern Hill")
    };
    let app = unzip("1.0.0", "installed");
    let program = app.join("The Last Lamp on Lantern Hill.exe");
    let config = fs::read(app.join("nsh/assets/nsh-updater.json")).expect("its configuration");
    let parsed = nsh_updater::Config::parse(&config).expect("a configuration");
    let bytes = fs::read(folder.join("latest.json")).expect("the list");
    let signature = fs::read(folder.join("latest.json.sig")).expect("its signature");
    let update = parsed
        .check(&bytes, Some(&signature), "windows-x86_64")
        .expect("it is signed")
        .expect("it is newer");
    let entry = update.delta.expect("a patch");
    let installed = Installation::of(&program, "com.example.game", &config).expect("installed");
    let mut base = Vec::new();
    assert_eq!(installed.delta_base(&mut base).expect("read"), entry.base);
    let file = entry.url.rsplit('/').next().expect("a name");
    let patch = fs::File::open(folder.join(file)).expect("the patch");
    let tar = place.path().join("new.tar");
    let out = fs::File::create(&tar).expect("a file");
    delta::apply(&base, patch, out, &entry.result).expect("it fits");
    installed.install(&tar).expect("installed");
    let game = Game::open(&app.join("game"), None).expect("a game");
    assert_eq!(
        game.info().version,
        latest["version"].as_str().expect("a version")
    );
}
