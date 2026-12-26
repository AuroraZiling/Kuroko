//! The full-length sample, `examples/midnight-band`: whether all of it is
//! reached, and whether an export of it is the same game.

use std::{collections::BTreeSet, fs, path::Path, thread};

use kuroko_runtime::{Game, Player, Step};
use kuroko_stage_gpu::{Offscreen, StageExtras};
use kuroko_vm::{Beat, StageSnapshot};
use serde_json::json;

use crate::{
    export::{asks, export},
    kuroko,
};

/// The options that lead to each ending, in the order that a reader needs:
/// the last is only open to one who has seen another.
const ROUTES: [(&str, &[usize]); 6] = [
    ("inland", &[0; 13]),
    ("small_station", &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
    ("harbor_lights", &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]),
    (
        "all_the_numbers",
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0],
    ),
    ("dead_air", &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3]),
    ("midnight_band", &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 2]),
];

fn sample(dir: &Path) {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/midnight-band");
    copy(&sample, &dir.join("game"));
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for entry in fs::read_dir(from).expect("the folder") {
        let entry = entry.expect("a file");
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to);
        } else {
            fs::copy(&path, &to).expect("copied");
        }
    }
}

#[test]
fn the_whole_sample_is_reached() {
    let dir = tempfile::tempdir().expect("a folder");
    sample(dir.path());
    let done = kuroko(dir.path(), &["playtest", "game", "--sweep", "--json"]);
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);
    let report = done.json();
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["endings_reached"], 6, "{report}");
    assert_eq!(report["beats_reached"], report["beats"], "{report}");
}

#[test]
fn a_call_declared_as_a_component_plays_the_same() {
    let dir = tempfile::tempdir().expect("a folder");
    sample(dir.path());
    let swept = || kuroko(dir.path(), &["playtest", "game", "--sweep", "--json"]).json();
    let inline = swept();
    let ui = dir.path().join("game/ui");
    fs::create_dir(ui.join("Tuner")).expect("a folder");
    fs::rename(ui.join("Tuner.tsx"), ui.join("Tuner/Tuner.tsx")).expect("moved");
    let results = ["numbers", "ship", "music", "static"];
    let component = json!({
        "id": "ui:Tuner", "kind": "ui", "name": "Tuner", "module": "./Tuner.tsx",
        "args_schema": { "night": { "type": "int", "editor": { "control": "number", "min": 1, "max": 5 } } },
        "returns_schema": { "type": "string" },
        "results": results.map(|value| json!({ "value": value, "name": value })),
    });
    fs::write(ui.join("Tuner/component.json"), component.to_string()).expect("written");
    let extensions = json!({ "components": ["./Tuner/component.json"] });
    fs::write(ui.join("extensions.json"), extensions.to_string()).expect("written");
    let check = kuroko(dir.path(), &["check", "game", "--json"]);
    assert_eq!(check.code, 0, "{}", check.stdout);
    assert_eq!(swept(), inline);
}

/// How many pictures are drawn at the same time.
const PAINTERS: usize = 6;

/// The stage with each file where the player reads it.
fn located(game: &Game, mut stage: StageSnapshot) -> StageSnapshot {
    let at = |path: &mut String| *path = game.address(path);
    if let Some(path) = stage.backdrop.as_mut().and_then(|it| it.path.as_mut()) {
        at(path);
    }
    let people = stage.characters.iter_mut().chain(&mut stage.props);
    people.flat_map(|person| &mut person.layers).for_each(at);
    stage
}

#[test]
fn the_exported_sample_plays_the_same() {
    let dir = tempfile::tempdir().expect("a folder");
    sample(dir.path());
    // Its own screen needs `nsh`; the storyboard of it does without.
    fs::remove_file(dir.path().join("game/ui/Tuner.tsx")).expect("its screen");
    asks(dir.path(), json!({ "webp": true, "pack": true }));
    // The stand-in for the player on Windows is no program to put an icon into.
    let done = export(dir.path(), "linux", "dist");
    assert_eq!(done.code, 0, "{}{}", done.stdout, done.stderr);

    let open = |folder: &str| Game::open(&dir.path().join(folder), None).expect("it opens");
    let (written, shipped) = (open("game"), open("dist/game"));
    let mut players = [&written, &shipped].map(|game| Player::new(game.clone()));
    let mut seen = BTreeSet::new();
    let mut stages = Vec::new();
    for (ending, route) in ROUTES {
        let mut route = route.iter().copied();
        let mut steps = players.each_mut().map(|player| player.start());
        loop {
            let [one, other] = steps.map(|step: Result<Step, _>| step.expect("the story goes on"));
            assert_eq!(one, other);
            let snapshot = players[0].vm().snapshot();
            // Nearly every line leaves the stage as it is.
            if seen.insert(json!(snapshot).to_string()) {
                stages.push((ending, snapshot));
            }
            let beat = one.view.beat;
            if let Beat::Ended(end) = &beat {
                assert_eq!(end.ending.as_deref(), Some(ending));
                break;
            }
            let choice = matches!(beat, Beat::Choice(_)).then(|| route.next().expect("a choice"));
            steps = players.each_mut().map(|player| match &beat {
                Beat::Choice(_) => player.choose(choice.unwrap_or_default()),
                Beat::Call(call) => {
                    let result = player.mock_return(&call.target);
                    player.resume_call(call.id, &result)
                }
                _ => player.advance(),
            });
        }
        assert_eq!(route.next(), None, "{ending}");
    }
    assert!(stages.len() > 50, "{}", stages.len());
    thread::scope(|scope| {
        for stages in stages.chunks(stages.len().div_ceil(PAINTERS)) {
            scope.spawn(|| alike(&written, &shipped, stages));
        }
    });
}

/// Draws each stage from the files of both games.
fn alike(written: &Game, shipped: &Game, stages: &[(&str, StageSnapshot)]) {
    let screen = Offscreen::open().expect("something that draws");
    for (ending, stage) in stages {
        let [one, other] = [written, shipped].map(|game| {
            let extras = StageExtras::of(written.story.project());
            let picture = screen.still(located(game, stage.clone()), "", extras, 480);
            picture.expect("it is drawn")
        });
        assert!(one == other, "{ending}: {stage:?}");
    }
}
