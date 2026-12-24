//! The map of the story, and the scenes that are read again.

use kuroko_runtime::{Game, Player, RemoteCommand};
use kuroko_vm::{AudioCommand, Beat};

use crate::{MANIFEST, source};

fn player() -> Player {
    let extra = r#""flowchart": "visited",
  "replays": [{ "title": "A sweet end", "scene": "ch01", "first": "sweet" }],
  "variables""#;
    let source = source().with("kuroko.json", MANIFEST.replace("\"variables\"", extra));
    Player::new(Game::from_source(&source).unwrap())
}

/// Reads the game up to its sweet ending.
fn to_the_end(player: &mut Player) {
    player.start().unwrap();
    player.advance().unwrap();
    player.advance().unwrap();
    player.choose(0).unwrap();
    let step = player.advance().unwrap();
    assert!(matches!(step.view.beat, Beat::Ended(_)));
}

fn music(audio: &[AudioCommand]) -> Vec<&str> {
    let music = audio.iter().filter_map(|command| match command {
        AudioCommand::PlayBgm { key, .. } => Some(key.as_str()),
        AudioCommand::StopBgm { .. } => Some("-"),
        _ => None,
    });
    music.collect()
}

#[test]
fn the_map_leads_back_from_the_title_screen() {
    let mut player = player();
    assert!(player.info().flowchart);
    to_the_end(&mut player);
    player.title();
    let map = player.story_map().unwrap();
    assert_eq!((map.seen, map.count, map.parts.len()), (2, 3, 2));
    let sweet = map.parts[1].id.clone().unwrap();
    assert!(map.parts[1].revisit && !map.parts[1].here);
    let step = player.revisit(&sweet).unwrap();
    assert!(step.instant && matches!(step.view.beat, Beat::Line(_)));
    assert_eq!(music(&step.frame.audio), ["calm"]);
    assert_eq!(player.vm().vars().get("sugar").unwrap().to_string(), "1");
    assert!(player.story_map().unwrap().parts[1].here);
}

#[test]
fn a_replay_stands_beside_the_story() {
    let mut player = player();
    assert!(!player.gallery().replays[0].open && player.replay(0, 1).is_err());
    to_the_end(&mut player);
    player.title();
    player.start().unwrap();
    let step = player.advance().unwrap();
    let kept = player.save(0).unwrap();
    player.take_profile();

    let replay = player.replay(0, 1).unwrap();
    // It is silent there.
    assert_eq!(music(&replay.frame.audio), ["-"]);
    assert_eq!(player.vm().vars().get("sugar").unwrap().to_string(), "0");
    assert!(player.save(0).is_err() && player.autosave(0).is_none());
    assert!(player.load(&kept).is_err() && player.revisit("ch01#start").is_err());
    assert!(player.start().is_err());
    // The settings are the player's own.
    let mut preferences = player.preferences().clone();
    preferences.text_speed = 7.0;
    player.set_preferences(preferences);
    let over = player.advance().unwrap();
    assert!(matches!(over.view.beat, Beat::Ended(_)) && !over.autosave);
    let profile: serde_json::Value = serde_json::from_str(&player.take_profile().unwrap()).unwrap();
    // It was read once, and once again just now.
    assert_eq!(profile["vars"]["cups"], 1);
    assert_eq!(profile["preferences"]["text_speed"], 7.0);

    let back = player.end_replay().unwrap();
    assert!(back.instant && back.view.beat == step.view.beat);
    assert_eq!(music(&back.frame.audio), ["calm"]);
    assert_eq!(player.save(0).unwrap(), kept);
    assert_eq!(player.preferences().text_speed, 7.0);

    // From the title screen it goes back there.
    player.title();
    player.replay(0, 1).unwrap();
    assert!(player.end_replay().is_none());
    assert_eq!(music(&player.title()), ["title"]);
    player.replay(0, 1).unwrap();
    // Studio does not wait for its end.
    player.remote(RemoteCommand::Start).unwrap().unwrap();
    assert!(player.save(0).is_ok());
}
