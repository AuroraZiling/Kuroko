//! A story as long as a full novel: about 5000 beats in fifty scenes, in two
//! languages. It has to open, be checked, be tried out and be saved in a time
//! that nobody waits for.
//!
//! The limits are for an unoptimized build, and about ten times what it took when
//! this was written: whoever breaks one made something a lot slower.

use std::{
    fmt::Write,
    sync::Arc,
    time::{Duration, Instant},
};

use kuroko_project::{MemorySource, Project, ProjectBundle, check};
use kuroko_runtime::{Game, Player};
use kuroko_vm::{Beat, PlaytestRunner, Story};

const SCENES: usize = 50;
const TURNS: usize = 14;

/// A scene: turns of six lines and a menu, whose ways come together again.
fn scene(number: usize) -> String {
    let mut out = format!(
        "---\nid: ch{number:02}\ntitle: Chapter {number}\n---\n\n## start\n\
         @bg place{} \"A place by the river\" transition=dissolve(1s)\n@bgm theme{}\n@show ren/normal at=left\n",
        number % 7,
        number % 5
    );
    for turn in 0..TURNS {
        let id = format!("{number}-{turn}");
        write!(
            out,
            "\nThe river goes past number {id}, slowly, with the leaves of the whole valley.\n\n\
             **Ren** (smile, voice=ren_{number:02}_{turn:02}): Did you count them? {{w=0.3}}I did, as far as {id}.\n\n\
             **Mio**: Nobody counts leaves, [b]not even here[/b], and not up to {id}.\n\n\
             @set mood += 1\n\
             **Ren**: Somebody has to be the first to do it.\n\n\
             @if mood > {most}\n\
             **Mio**: You are in a very good mood today.\n\n\
             @else\n\
             **Mio**: You are quiet today.\n\n\
             @endif\n\
             @choice\n\
             - Count with Ren ({id}) -> @set mood += 1; @jump #together{turn}\n\
             - Look at the water ({id}) -> @jump #together{turn}\n\n\
             ## together{turn}\n\
             @move ren at=center duration=0.5s\n",
            // Between none and all of the leaves counted, from the second turn on.
            most = if turn == 0 { 0 } else { turn + 1 },
        )
        .unwrap();
    }
    if number + 1 < SCENES {
        write!(
            out,
            "\nEvening.\n\n@set mood = 0\n@jump ch{:02}#start\n",
            number + 1
        )
        .unwrap();
    } else {
        out += "\nIt was the last one.\n\n@ending counted \"All of them\"\n";
    }
    named(&out, number)
}

/// Gives each beat the id that translations go by.
fn named(scene: &str, number: usize) -> String {
    let mut out = String::new();
    let mut beats = 0;
    for (at, line) in scene.lines().enumerate() {
        let is_beat = line.starts_with(|first: char| first == '*' || first.is_ascii_uppercase());
        if at > 3 && (is_beat || line == "@choice") {
            beats += 1;
            writeln!(out, "<!-- @id ch{number:02}_{beats:04} -->").unwrap();
        }
        writeln!(out, "{line}").unwrap();
    }
    out
}

/// The whole story in another language, or what passes for one.
fn translated(source: MemorySource) -> MemorySource {
    let mut words = Project::load(&source).unwrap().project.extract("ja");
    let turned = |text: &str| text.replace("the", "das").replace("river", "Fluss");
    for beat in words.beats.values_mut() {
        beat.text = beat.source.as_deref().map(turned);
        for option in &mut beat.options {
            option.text = turned(&option.source);
        }
    }
    for text in words.names.values_mut().chain(words.titles.values_mut()) {
        *text = "x".to_owned();
    }
    let missing = words.progress().missing;
    assert_eq!(missing, 0);
    source.with("locales/ja.json", serde_json::to_string(&words).unwrap())
}

fn source() -> MemorySource {
    let manifest = r#"{
      "schema_version": 1, "id": "com.example.leaves", "title": "Leaves", "version": "1.0.0",
      "entry_scene": "ch00", "variables": { "mood": { "type": "int", "default": 0 } },
      "locales": { "default": "en", "supported": ["en", "ja"] }
    }"#;
    let mut source = MemorySource::new()
        .with("kuroko.json", manifest)
        .with("characters/ren.yaml", "id: ren\nname: Ren\n")
        .with("characters/mio.yaml", "id: mio\nname: Mio\n");
    for number in 0..SCENES {
        source = source.with(format!("scenes/ch{number:02}.scene.md"), scene(number));
    }
    translated(source)
}

/// Does something a few times and keeps the best, which other tests at the same
/// time disturb the least.
fn within<T>(what: &str, limit: Duration, mut work: impl FnMut() -> T) -> T {
    let mut best = Duration::MAX;
    let mut last = None;
    for _ in 0..5 {
        let start = Instant::now();
        last = Some(work());
        best = best.min(start.elapsed());
        if best < limit {
            break;
        }
    }
    println!("{what}: {best:.0?} of {limit:.0?}");
    assert!(
        best < limit,
        "{what} took {best:.0?}, more than {limit:.0?}"
    );
    last.unwrap()
}

#[test]
fn a_story_of_five_thousand_beats_is_quick() {
    let ms = Duration::from_millis;
    let source = source();
    let loaded = within("loading", ms(700), || Project::load(&source).unwrap());
    let report = within("checking", ms(500), || check(&loaded));
    let errors = report.diagnostics.iter();
    let errors: Vec<_> = errors
        .filter(|found| !found.code.as_str().starts_with("KRK-W"))
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");

    let story = Arc::new(Story::new(loaded.project));
    assert!(
        (4500..5500).contains(&story.beat_count()),
        "{} beats",
        story.beat_count()
    );
    let runner = PlaytestRunner::new(Arc::clone(&story));
    let swept = within("sweeping", ms(3000), || runner.sweep());
    assert!(swept.passed() && swept.complete, "{swept:#?}");
    // Nobody is in a good mood at the start of a day.
    assert_eq!(swept.beats_reached + SCENES, swept.beats);

    // The game as it is exported, and somebody who has read all of it.
    let bundle = serde_json::to_string(&ProjectBundle::new(&source).unwrap()).unwrap();
    let game = within("opening the game", ms(1000), || {
        Game::from_bundle(&bundle).unwrap()
    });
    let mut player = Player::new(game);
    let mut slowest = Duration::ZERO;
    player.start().unwrap();
    loop {
        let start = Instant::now();
        let before = player.vm().view().beat.clone();
        match before {
            Beat::Ended(_) => break,
            Beat::Choice(_) => player.choose(1).unwrap(),
            _ => player.advance().unwrap(),
        };
        slowest = slowest.max(start.elapsed());
    }
    println!("the slowest step: {slowest:.0?}");
    assert!(slowest < ms(100));
    player.rollback(1).unwrap();
    let save = within("saving", ms(20), || player.save(0).unwrap());
    let size = serde_json::to_string(&save).unwrap().len();
    println!("a save: {} KB", size / 1024);
    assert!(size < 200_000, "a save has {size} bytes");
    within("loading a save", ms(50), || player.load(&save).unwrap());
    within("the profile", ms(100), || player.take_profile());
}
