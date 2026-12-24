//! What earlier versions of Kuroko left: games, saves and progress that every
//! later version has to open. `tests/saves/<version>/` keeps them, as
//! `COMPATIBILITY.md` promises.
//!
//! A new version adds its own with
//! `cargo test -p kuroko-runtime --test runtime -- --ignored write_saves`.
//! Those of a version that was released never change again.

use std::{
    fs,
    path::{Path, PathBuf},
};

use kuroko_project::{DirSource, ProjectBundle};
use kuroko_runtime::{Game, Player, StoredSave};
use kuroko_vm::Beat;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::languages::plain;

/// A game as it was exported, and one that somebody played.
#[derive(Serialize, Deserialize)]
struct Kept {
    /// The bundle, as a text.
    game: String,
    /// The options chosen, menu by menu.
    route: Vec<usize>,
    /// The profile at the end.
    profile: String,
    /// The values in it.
    persistent: Value,
    /// What a reader had before them at each beat, and the save of some.
    beats: Vec<(Value, Option<StoredSave>)>,
}

fn folder(version: &str) -> PathBuf {
    let saves = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/saves");
    saves.join(version)
}

/// What a reader has before them, in words that no version changes.
fn seen(player: &Player) -> Value {
    let beat = match &player.vm().view().beat {
        Beat::Line(line) => json!([
            line.speaker.as_ref().map(|who| &who.name),
            plain(&line.runs)
        ]),
        Beat::Choice(choice) => {
            let options = choice.options.iter();
            let options = options.map(|option| (plain(&option.runs), option.enabled));
            json!(options.collect::<Vec<_>>())
        }
        Beat::Call(call) => json!({ "calls": call.target, "with": call.args }),
        beat => unreachable!("nobody saves at {beat:?}"),
    };
    json!({ "beat": beat, "variables": variables(player, false) })
}

/// The variables, either those of the story or those of all playthroughs.
fn variables(player: &Player, persistent: bool) -> Value {
    let mut all = json!(player.vm().variables());
    let variables = all.as_object_mut().unwrap();
    variables.retain(|name, _| name.starts_with("persistent.") == persistent);
    all
}

/// Goes on from a beat as the route says.
fn go_on(player: &mut Player, route: &mut impl Iterator<Item = usize>) -> bool {
    let done = match player.vm().view().beat.clone() {
        Beat::Ended(_) => return false,
        Beat::Choice(_) => player.choose(route.next().expect("the route goes to an ending")),
        Beat::Call(call) => {
            let result = player.mock_return(&call.target);
            player.resume_call(call.id, &result)
        }
        _ => player.advance(),
    };
    done.expect("the story goes on");
    true
}

fn play(game: &str, route: &[usize]) -> (Player, Vec<(Value, Option<StoredSave>)>) {
    let mut player = Player::new(Game::from_bundle(game).expect("the game opens"));
    player.start().expect("it starts");
    let (mut beats, mut left) = (Vec::new(), route.iter().copied());
    loop {
        // A save during a pause or a video is of the beat before it.
        let passing = matches!(player.vm().view().beat, Beat::Wait(_) | Beat::Video(_));
        if !passing && let Ok(save) = player.save(1_700_000_000_000) {
            beats.push((seen(&player), Some(save)));
        }
        if !go_on(&mut player, &mut left) {
            return (player, beats);
        }
    }
}

#[test]
fn games_and_saves_of_every_version_open() {
    let mut versions = 0;
    for version in fs::read_dir(folder("")).unwrap() {
        let version = version.unwrap().path();
        let name = version.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with(|first: char| first.is_ascii_digit()) {
            continue;
        }
        versions += 1;
        for kept in fs::read_dir(&version).unwrap() {
            let path = kept.unwrap().path();
            let kept: Kept = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            still_opens(&kept, &path.display().to_string());
        }
    }
    assert!(versions > 0);
}

fn still_opens(kept: &Kept, from: &str) {
    // The same way through the story is the same story.
    let (_, now) = play(&kept.game, &kept.route);
    assert_eq!(now.len(), kept.beats.len(), "{from}");
    for (at, ((now, _), (then, _))) in now.iter().zip(&kept.beats).enumerate() {
        assert_eq!(now, then, "{from}, beat {at}");
    }
    for (at, (then, save)) in kept.beats.iter().enumerate() {
        let Some(save) = save else {
            continue;
        };
        let mut player = Player::new(Game::from_bundle(&kept.game).unwrap());
        assert!(
            player.restore(&kept.profile),
            "{from}: the profile is whole"
        );
        assert_eq!(variables(&player, true), kept.persistent, "{from}");
        let step = player
            .load(save)
            .unwrap_or_else(|error| panic!("{from}, beat {at}: {error}"));
        assert_eq!(&seen(&player), then, "{from}, beat {at}");
        // The stage is there at once, with its music.
        assert!(
            step.instant && !step.frame.audio.is_empty(),
            "{from}, beat {at}"
        );
        let settled = &player.save(0).unwrap().stage;
        for part in ["backdrop", "characters", "props"] {
            assert_eq!(settled[part], save.stage[part], "{from}, beat {at}: {part}");
        }
        // From there it goes on, and back.
        let menus = kept.beats[..at].iter().filter(|(seen, _)| is_menu(seen));
        let met = menus.count();
        let mut left = kept.route.iter().copied().skip(met);
        while go_on(&mut player, &mut left) {}
        player.load(save).unwrap();
        if at > 0 {
            player.rollback(1).unwrap();
            assert_eq!(
                seen(&player),
                kept.beats[at - 1].0,
                "{from}, before beat {at}"
            );
        }
    }
}

fn is_menu(seen: &Value) -> bool {
    seen["beat"][0].is_array()
}

/// Writes the games, the saves and the profiles of this version.
#[test]
#[ignore = "writes files: run it before a release"]
fn write_saves() {
    let folder = folder(env!("CARGO_PKG_VERSION"));
    fs::create_dir_all(&folder).unwrap();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let games = [
        (
            "harbor",
            here.join("tests/saves/harbor"),
            [vec![0, 1], vec![1, 0]],
        ),
        (
            "starter",
            here.join("../../templates/starter-game"),
            [vec![0, 0], vec![0, 1]],
        ),
    ];
    for (name, game, routes) in games {
        let source = DirSource::new(&game).unwrap();
        let bundle = ProjectBundle::new(&source).unwrap();
        let game = serde_json::to_string(&bundle).unwrap();
        for (number, route) in routes.into_iter().enumerate() {
            let (mut player, mut beats) = play(&game, &route);
            // Each save has the beats before it: a few are as good as all.
            let every = beats.len().div_ceil(12);
            for (at, (_, save)) in beats.iter_mut().enumerate() {
                if at % every != 0 {
                    *save = None;
                }
            }
            let kept = Kept {
                game: game.clone(),
                route,
                profile: player.take_profile().expect("something was read"),
                persistent: variables(&player, true),
                beats,
            };
            let file = folder.join(format!("{name}-{number}.json"));
            fs::write(file, serde_json::to_string(&kept).unwrap()).unwrap();
        }
    }
}
