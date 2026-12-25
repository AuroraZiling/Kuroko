//! What earlier versions of Kuroko left: games, saves and progress that every
//! later version has to open. `tests/saves/<version>/` keeps them, as
//! `COMPATIBILITY.md` promises.
//!
//! A new version adds its own with
//! `cargo test -p kuroko-runtime --test runtime -- --ignored write_saves`, and
//! writes them again when what is in a save changes before it is released.
//! Those of a version that was released never change again. `0.1.0-dev` has
//! those of format 1, from before the first release.

use std::{
    fs,
    path::{Path, PathBuf},
};

use kuroko_project::{DirSource, ProjectBundle};
use kuroko_runtime::{Game, Player, StoredSave};
use kuroko_vm::{Beat, Visits};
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
    /// The last visits to the labels of the story, which the map leads back to.
    #[serde(default)]
    visits: Value,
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
            let from = path.display().to_string();
            still_opens(&kept, &from);
            if !kept.visits.is_null() {
                leads_back(&kept, &from);
            }
        }
    }
    assert!(versions > 0);
}

/// Whoever changes what is in a save has to keep it for later versions as well.
#[test]
fn this_version_has_its_own_saves() {
    let version = env!("CARGO_PKG_VERSION");
    let advice = format!(
        "write those of {version} anew with `cargo test -p kuroko-runtime --test runtime -- \
         --ignored write_saves`, or raise the version first if {version} was released"
    );
    let files: Vec<_> = fs::read_dir(folder(version))
        .unwrap_or_else(|_| panic!("there are no saves: {advice}"))
        .map(|kept| kept.unwrap().path())
        .collect();
    let ways: usize = games().iter().map(|(_, _, routes)| routes.len()).sum();
    assert_eq!(files.len(), ways, "{advice}");
    for path in files {
        let then: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let Kept { game, route, .. } = serde_json::from_value(then.clone()).unwrap();
        let now = serde_json::to_value(kept(&game, route)).unwrap();
        for (part, now) in now.as_object().unwrap() {
            assert!(
                *now == then[part],
                "the {part} in {} are not what this version writes: {advice}",
                path.display()
            );
        }
    }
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
        for part in STAGE {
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

/// What is on a stage.
const STAGE: [&str; 7] = [
    "backdrop",
    "video",
    "characters",
    "props",
    "camera",
    "camera_animation",
    "effects",
];

/// The map leads to where the reader was at the last visit to each label.
fn leads_back(kept: &Kept, from: &str) {
    let visits = serde_json::to_vec(&kept.visits).unwrap();
    let mut player = Player::new(Game::from_bundle(&kept.game).unwrap());
    assert!(player.restore(&kept.profile));
    player.restore_visits(Visits::read(&visits).expect("the visits are whole"));
    let map = player.story_map().expect("the game has a map");
    let parts: Vec<_> = map.parts.into_iter().filter(|part| part.revisit).collect();
    assert!(parts.len() > 2, "{from}");
    for part in parts {
        let id = part.id.expect("it was seen");
        player.revisit(&id).unwrap();
        let there = seen(&player);
        let mut was = kept.beats.iter().map(|(seen, _)| seen);
        assert!(was.any(|was| *was == there), "{from}, {id}: {there}");
    }
}

fn is_menu(seen: &Value) -> bool {
    seen["beat"][0].is_array()
}

/// The games that versions keep, and two ways through each. `harbor` and the
/// starter are what a game was at first, and `island` has what came later: what
/// a save learns anew belongs there.
fn games() -> [(&'static str, PathBuf, [Vec<usize>; 2]); 3] {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let starter = here.join("../../templates/starter-game");
    let saves = here.join("tests/saves");
    [
        ("harbor", saves.join("harbor"), [vec![0, 1], vec![1, 0]]),
        ("island", saves.join("island"), [vec![0, 1], vec![1, 0]]),
        ("starter", starter, [vec![0, 0], vec![0, 1]]),
    ]
}

/// Plays `game` along `route`, and keeps what comes of it.
fn kept(game: &str, route: Vec<usize>) -> Kept {
    let (mut player, mut beats) = play(game, &route);
    // Each save has the beats before it: a few are as good as all.
    let every = beats.len().div_ceil(12);
    for (at, (_, save)) in beats.iter_mut().enumerate() {
        if at % every != 0 {
            *save = None;
        }
    }
    let visits = player.take_visits().filter(|visits| !visits.is_empty());
    Kept {
        game: game.to_owned(),
        route,
        profile: player.take_profile().expect("something was read"),
        persistent: variables(&player, true),
        visits: json!(visits),
        beats,
    }
}

/// Writes the games, the saves and the profiles of this version.
#[test]
#[ignore = "writes files: run it before a release"]
fn write_saves() {
    let folder = folder(env!("CARGO_PKG_VERSION"));
    fs::create_dir_all(&folder).unwrap();
    for (name, game, routes) in games() {
        let source = DirSource::new(&game).unwrap();
        let bundle = ProjectBundle::new(&source).unwrap();
        let game = serde_json::to_string(&bundle).unwrap();
        for (number, route) in routes.into_iter().enumerate() {
            let kept = serde_json::to_string(&kept(&game, route)).unwrap();
            fs::write(folder.join(format!("{name}-{number}.json")), kept).unwrap();
        }
    }
}
