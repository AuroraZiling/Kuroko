//! Games in folders: archives, patches and extra content.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use kuroko_files::{BUNDLE, Key, PACK_FORMAT, PackInfo};
use kuroko_project::ProjectBundle;
use kuroko_runtime::{Game, PackProblemKind, PackState, Player, StoredSave};
use kuroko_vm::Beat;
use tempfile::TempDir;

use crate::{MANIFEST, SCENE, languages::plain};

/// An exported game, and the key of its author.
struct Shipped {
    folder: TempDir,
    key: Key,
}

impl Shipped {
    fn new() -> Self {
        let shipped = Self {
            folder: tempfile::tempdir().unwrap(),
            key: Key::generate().unwrap(),
        };
        let mut manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
        manifest["updates"]["public_key"] = shipped.key.public().to_string().into();
        let files = [
            ("kuroko.json", manifest.to_string()),
            ("scenes/ch01.scene.md", SCENE.to_owned()),
        ];
        shipped.write("game", &files, &["assets/bg/shop.png"]);
        shipped
    }

    fn path(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    /// Writes a bundle with these files into `folder`.
    fn write(&self, folder: &str, files: &[(&str, String)], assets: &[&str]) {
        let folder = self.path(folder);
        for asset in assets {
            let path = folder.join(asset);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, folder.file_name().unwrap().as_encoded_bytes()).unwrap();
        }
        let files = files.iter().cloned();
        let bundle = ProjectBundle {
            format: 1,
            files: files.map(|(path, text)| (path.to_owned(), text)).collect(),
            assets: assets.iter().map(|&asset| asset.to_owned()).collect(),
            stored: BTreeMap::new(),
        };
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(BUNDLE), serde_json::to_string(&bundle).unwrap()).unwrap();
    }

    /// Puts a pack beside the game, changed by `change` before it is signed.
    fn pack(
        &self,
        id: &str,
        files: &[(&str, String)],
        assets: &[&str],
        change: impl FnOnce(&mut PackInfo),
    ) {
        let folder = format!("packs/{id}");
        self.write(&folder, files, assets);
        let mut info = PackInfo {
            format: PACK_FORMAT,
            id: id.to_owned(),
            title: format!("The {id}"),
            version: "1.0.0".parse().unwrap(),
            game: "com.example.tea".to_owned(),
            fits: "=1.2.0".parse().unwrap(),
            makes: None,
            removed: Vec::new(),
            files: BTreeMap::new(),
            signature: None,
        };
        change(&mut info);
        info.seal(&self.path(&folder), &self.key).unwrap();
    }

    fn open(&self) -> Game {
        Game::open(&self.path("game"), None).unwrap()
    }

    fn packs(&self) -> Vec<PackState> {
        self.open().info().packs
    }
}

fn manifest(version: &str) -> (&'static str, String) {
    ("kuroko.json", MANIFEST.replace("1.2.0", version))
}

fn scene(from: &str, to: &str) -> (&'static str, String) {
    assert!(SCENE.contains(from));
    ("scenes/ch01.scene.md", SCENE.replace(from, to))
}

/// Why a pack is not used.
fn message(pack: &PackState) -> &str {
    let problem = pack.problem.as_ref();
    problem.map_or("", |problem| &problem.message)
}

/// What the first line says.
fn first_line(game: Game) -> String {
    let mut player = Player::new(game);
    let step = player.start().unwrap();
    let Beat::Line(line) = &step.view.beat else {
        panic!("a line: {:?}", step.view.beat);
    };
    plain(&line.runs)
}

#[test]
fn a_patch_changes_the_game_and_its_version() {
    let shipped = Shipped::new();
    assert_eq!(first_line(shipped.open()), "Rain on the window.");
    assert!(shipped.packs().is_empty());

    let changes = [
        manifest("1.3.0"),
        scene("Rain on the window.", "Snow on the window."),
    ];
    shipped.pack("update", &changes, &["assets/bg/shop.png"], |info| {
        info.makes = Some("1.3.0".parse().unwrap());
    });
    let game = shipped.open();
    assert_eq!(game.info().version, "1.3.0");
    assert_eq!(game.info().packs[0].problem, None);
    let files = game.files.clone().unwrap();
    assert_eq!(files.read("assets/bg/shop.png").unwrap(), b"update");
    assert!(
        game.address("assets/bg/shop.png")
            .ends_with("/packs/update/assets/bg/shop.png")
    );
    assert_eq!(first_line(game), "Snow on the window.");

    // Without it the game is what it was.
    fs::remove_dir_all(shipped.path("packs/update")).unwrap();
    let game = shipped.open();
    assert_eq!(game.info().version, "1.2.0");
    assert_eq!(first_line(game), "Rain on the window.");
}

#[test]
fn a_pack_that_breaks_the_game_is_left_away() {
    let shipped = Shipped::new();
    let broken = r#"{ "entry_scene": 7 }"#.to_owned();
    shipped.pack("broken", &[("kuroko.json", broken)], &[], |_| {});
    let problem = message(&shipped.packs()[0]).to_owned();
    assert!(
        problem.contains("the game does not open with it"),
        "{problem}"
    );
    assert_eq!(first_line(shipped.open()), "Rain on the window.");
}

#[test]
fn a_save_of_before_a_patch_loads_after_it() {
    let shipped = Shipped::new();
    let mut player = Player::new(shipped.open());
    player.start().unwrap();
    player.advance().unwrap();
    let saved = player.save(1).unwrap().write().unwrap();

    let line = "Rain on the window.";
    let changes = [
        manifest("1.3.0"),
        scene(line, &format!("{line}\n\nAnd on the door.")),
    ];
    shipped.pack("update", &changes, &[], |info| {
        info.makes = Some("1.3.0".parse().unwrap());
    });
    let mut player = Player::new(shipped.open());
    let step = player.load(&StoredSave::read(&saved).unwrap()).unwrap();
    let Beat::Line(line) = &step.view.beat else {
        panic!("a line: {:?}", step.view.beat);
    };
    assert_eq!(plain(&line.runs), "Sugar?");
}

#[test]
fn patches_follow_each_other_and_extra_content_them() {
    let shipped = Shipped::new();
    let makes = |fits: &str, version: &str| {
        let (fits, version) = (fits.parse().unwrap(), version.parse().unwrap());
        move |info: &mut PackInfo| {
            info.fits = fits;
            info.makes = Some(version);
        }
    };
    let says = |what: &str| scene("Rain on the window.", what);
    shipped.pack(
        "b",
        &[manifest("1.3.0"), says("Three.")],
        &[],
        makes("=1.2.0", "1.3.0"),
    );
    shipped.pack(
        "a",
        &[manifest("1.4.0"), says("Four.")],
        &[],
        makes("=1.3.0", "1.4.0"),
    );
    // One that nothing leads to, and one that is behind.
    shipped.pack("c", &[manifest("1.9.0")], &[], makes("=1.8.0", "1.9.0"));
    shipped.pack("d", &[manifest("1.1.0")], &[], makes("*", "1.1.0"));
    let extra = "---\nid: extra\n---\n\n## start\nThe beach.\n@ending beach \"Sun\"\n";
    let extra = [("scenes/extra.scene.md", extra.to_owned())];
    shipped.pack("beach", &extra, &[], |info| {
        info.fits = "^1.4".parse().unwrap();
    });
    shipped.pack("old", &extra, &[], |_| {});

    let game = shipped.open();
    assert_eq!(game.info().version, "1.4.0");
    let packs = game.info().packs;
    let states: Vec<_> = packs
        .iter()
        .map(|pack| (&*pack.id, pack.problem.is_none()))
        .collect();
    assert_eq!(
        states,
        [
            ("b", true),
            ("a", true),
            ("c", false),
            ("beach", true),
            ("old", false),
        ]
    );
    assert_eq!(
        message(&packs[4]),
        "it is for version =1.2.0 of the game, and this is 1.4.0"
    );
    assert!(
        game.story
            .endings()
            .iter()
            .any(|ending| ending.id == "beach")
    );
    assert_eq!(first_line(game), "Four.");
}

#[test]
fn a_pack_that_is_not_the_authors_is_refused() {
    let shipped = Shipped::new();
    let changes = [scene("Rain", "Frogs")];
    shipped.pack("a", &changes, &[], |_| {});
    let signed = fs::read_to_string(shipped.path("packs/a/pack.json")).unwrap();
    let lines: Vec<_> = signed.lines().collect();
    let unsigned: Vec<_> = lines
        .iter()
        .filter(|line| !line.contains("\"signature\""))
        .copied()
        .collect();
    let unsigned = unsigned.join("\n").replace("},\n}", "}\n}");
    fs::write(shipped.path("packs/a/pack.json"), unsigned).unwrap();
    // One of another game, by the same author.
    shipped.pack("b", &changes, &[], |info| {
        info.game = "com.example.coffee".to_owned();
    });
    let theirs = Shipped {
        key: Key::generate().unwrap(),
        ..shipped
    };
    theirs.pack("c", &changes, &[], |_| {});

    let packs = theirs.packs();
    let kinds: Vec<_> = packs
        .iter()
        .map(|pack| pack.problem.as_ref().unwrap().kind)
        .collect();
    use PackProblemKind::{OtherGame, Stranger};
    assert_eq!(kinds, [Stranger, OtherGame, Stranger]);
    let problems: Vec<_> = packs.iter().map(message).collect();
    assert_eq!(
        problems,
        [
            "it is not signed",
            "it is for the game `com.example.coffee`",
            "its signature is not the game's author's",
        ]
    );
    assert_eq!(first_line(theirs.open()), "Rain on the window.");
}

#[test]
fn of_two_with_an_id_the_newer_counts() {
    let shipped = Shipped::new();
    shipped.pack("one", &[scene("Rain", "Old rain")], &[], |info| {
        info.id = "rain".to_owned();
    });
    shipped.pack("two", &[scene("Rain", "New rain")], &[], |info| {
        info.id = "rain".to_owned();
        info.version = "1.10.0".parse().unwrap();
    });
    shipped.pack("three", &[scene("Rain", "Newish rain")], &[], |info| {
        info.id = "rain".to_owned();
        info.version = "1.9.0".parse().unwrap();
    });
    assert_eq!(shipped.packs().len(), 1);
    assert_eq!(first_line(shipped.open()), "New rain on the window.");
}

#[test]
fn packs_in_the_players_data_count_as_well() {
    let shipped = Shipped::new();
    shipped.pack("a", &[scene("Rain", "Hail")], &[], |_| {});
    let data = tempfile::tempdir().unwrap();
    let place = data.path().join("packs");
    fs::rename(shipped.path("packs"), &place).unwrap();
    let open = |data: Option<&Path>| Game::open(&shipped.path("game"), data).unwrap();
    assert_eq!(first_line(open(None)), "Rain on the window.");
    assert_eq!(first_line(open(Some(data.path()))), "Hail on the window.");
}

#[test]
fn an_update_takes_no_packs_away() {
    let shipped = Shipped::new();
    let hail = [scene("Rain", "Hail")];
    shipped.pack("a", &hail, &["assets/bg/shop.png"], |_| {});
    let data = tempfile::tempdir().unwrap();
    let open = || Game::open(&shipped.path("game"), Some(data.path())).unwrap();
    open().keep_packs()().unwrap();
    // A second time changes nothing, a newer one lies beside the first.
    open().keep_packs()().unwrap();
    let kept = || fs::read_dir(data.path().join("packs")).unwrap().count();
    assert_eq!(kept(), 1);
    shipped.pack("a", &[scene("Rain", "Snow")], &[], |info| {
        info.version = "1.1.0".parse().unwrap();
    });
    open().keep_packs()().unwrap();
    assert_eq!(kept(), 2);

    // The update: everything beside the program is new.
    fs::remove_dir_all(shipped.path("packs")).unwrap();
    let game = open();
    let [pack] = &game.info().packs[..] else {
        panic!("one pack: {:?}", game.info().packs);
    };
    assert_eq!(
        (pack.version.as_deref(), &pack.problem),
        (Some("1.1.0"), &None)
    );
    assert_eq!(first_line(game), "Snow on the window.");
}
