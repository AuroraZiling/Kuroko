use kuroko_runtime::{Click, Game, GameError};
use kuroko_vm::{AudioCommand, Beat, Preferences};
use serde_json::json;

use crate::player;

fn plays(audio: &[AudioCommand], file: &str) -> bool {
    audio
        .iter()
        .any(|command| serde_json::to_value(command).unwrap()["path"] == file)
}

#[test]
fn a_game_tells_about_itself() {
    let info = player().game().info();
    assert_eq!((&*info.id, &*info.title), ("com.example.tea", "Tea"));
    assert_eq!(info.title_image.as_deref(), Some("assets/bg/title.jpg"));
    assert_eq!(info.cast.len(), 1);
    assert!(info.voiced && info.gallery && info.custom_ui && !info.custom_hud);
    assert!(info.packs.is_empty() && !info.updates);
}

#[test]
fn a_host_gets_the_addresses_of_files() {
    let mut bundle = crate::bundle();
    bundle.stored.insert(
        "assets/bg/shop.png".to_owned(),
        "assets/bg/shop.webp".to_owned(),
    );
    let game = Game::from_bundle(&serde_json::to_string(&bundle).unwrap()).unwrap();
    assert_eq!(game.address("assets/bg/shop.png"), "assets/bg/shop.webp");
    assert_eq!(
        game.address("assets/bg/100% 凛.png"),
        "assets/bg/100%25%20%E5%87%9B.png"
    );
}

#[test]
fn bad_bundles_are_refused() {
    assert!(matches!(Game::from_bundle("{"), Err(GameError::Bundle(_))));
    let newer = r#"{ "format": 99, "files": {}, "assets": [] }"#;
    assert!(matches!(
        Game::from_bundle(newer),
        Err(GameError::Format(99))
    ));
    let empty = r#"{ "format": 1, "files": {}, "assets": [] }"#;
    assert!(matches!(Game::from_bundle(empty), Err(GameError::Load(_))));
}

#[test]
fn a_story_plays_to_its_end() {
    let mut player = player();
    let step = player.start().unwrap();
    assert!(step.frame.last);
    assert!(plays(&step.frame.audio, "assets/audio/bgm/calm.ogg"));
    assert_eq!(player.interrupt_kind(), "snapped");
    assert_eq!(player.interrupt_kind(), "settled");

    let step = player.advance().unwrap();
    assert!(plays(&step.frame.audio, "assets/audio/voice/ren_001.ogg"));
    assert!(matches!(step.view.beat, Beat::Line(_)));
    assert!(matches!(
        player.advance().unwrap().view.beat,
        Beat::Choice(_)
    ));

    let Beat::Call(call) = player.choose(1).unwrap().view.beat else {
        panic!("the bitter branch calls a screen");
    };
    assert_eq!(player.mock_return(&call.target), json!(2));
    assert!(player.resume_call(call.id, &json!("two")).is_err());
    player.resume_call(call.id, &json!(5)).unwrap();
    assert_eq!(json!(player.vm().variables())["sugar"], 5);
    assert!(matches!(
        player.advance().unwrap().view.beat,
        Beat::Ended(_)
    ));
}

#[test]
fn the_title_has_its_own_music() {
    let mut player = player();
    assert!(plays(&player.title(), "assets/audio/bgm/title.ogg"));
    // The story's music takes over by a crossfade.
    let audio = player.start().unwrap().frame.audio;
    assert!(plays(&audio, "assets/audio/bgm/calm.ogg"));
    assert!(!format!("{audio:?}").contains("StopBgm"));
    // Leaving for the title and coming back starts the music again.
    player.title();
    let audio = player.start().unwrap().frame.audio;
    assert!(plays(&audio, "assets/audio/bgm/calm.ogg"));
}

#[test]
fn saves_bring_back_the_beat_and_its_picture() {
    let mut playing = player();
    assert!(playing.save(0).is_err(), "nothing to save on the title");
    playing.start().unwrap();
    playing.advance().unwrap();
    let stored = playing.save(1_700_000_000_000).unwrap();
    assert_eq!(stored.stage["backdrop"]["key"], "shop");

    let mut later = player();
    let step = later.load(&stored).unwrap();
    assert!(step.instant);
    assert_eq!(step.view, playing.vm().view().clone().into_shown());
    assert!(plays(&step.frame.audio, "assets/audio/bgm/calm.ogg"));
    assert_eq!(later.rollback(1).unwrap().view.rollback, 0);
}

#[test]
fn the_gallery_keeps_secrets_until_they_are_found() {
    let mut player = player();
    let gallery = player.gallery();
    assert_eq!(gallery.images.len(), 1);
    assert_eq!(gallery.images[0].key, "");
    assert_eq!(gallery.images[0].description, None);
    assert!(gallery.endings.iter().all(|ending| ending.title.is_none()));

    player.start().unwrap();
    player.advance().unwrap();
    player.advance().unwrap();
    player.choose(0).unwrap();
    player.advance().unwrap();
    let gallery = player.gallery();
    assert_eq!(gallery.images[0].key, "smile");
    let reached: Vec<_> = gallery.endings.iter().map(|e| e.title.as_deref()).collect();
    assert_eq!(reached, [None, Some("Sweet Tea")]);
}

#[test]
fn the_profile_survives_a_restart() {
    let mut player = player();
    assert_eq!(player.take_profile(), None);
    player.set_preferences(Preferences {
        text_speed: 60.0,
        bgm_volume: 7.0,
        ..Preferences::default()
    });
    assert_eq!(player.audio_config().bgm, 1.0, "held to its range");
    player.start().unwrap();
    player.advance().unwrap();
    let profile = player.take_profile().unwrap();
    assert_eq!(player.take_profile(), None);

    let mut later = crate::player();
    assert!(later.restore(&profile));
    assert_eq!(later.preferences().text_speed, 60.0);
    assert!(later.start().unwrap().view.seen);
}

#[test]
fn a_damaged_profile_keeps_what_can_be_read() {
    let mut player = player();
    player.start().unwrap();
    player.advance().unwrap();
    player.advance().unwrap();
    player.choose(0).unwrap();
    player.advance().unwrap();
    let whole = player.take_profile().unwrap();
    let mut stored: serde_json::Value = serde_json::from_str(&whole).unwrap();
    stored["heard_bgm"] = json!("calm");
    stored["seen_beats"][0] = json!(7);
    stored["vars"]["cups"] = json!({ "of": "tea" });
    stored["vars"]["gone"] = json!(1);
    stored["preferences"]["bgm_volume"] = json!("loud");
    stored["preferences"]["text_speed"] = json!(60.0);

    let mut later = crate::player();
    assert!(!later.restore(&stored.to_string()));
    assert_eq!(later.preferences().text_speed, 60.0);
    assert_eq!(
        later.preferences().bgm_volume,
        Preferences::default().bgm_volume
    );
    let gallery = later.gallery();
    assert!(gallery.images[0].unlocked && gallery.endings.iter().any(|ending| ending.reached));
    let kept = &later.vm().persistent();
    assert!(!kept.seen_beats.is_empty() && kept.heard_bgm.is_empty());
    // It is whole again from here on.
    let mended = later.take_profile().expect("it is to be stored");
    assert!(crate::player().restore(&mended));

    // Of one that is not even JSON there is nothing left but the game.
    let mut fresh = crate::player();
    assert!(!fresh.restore(&whole[..whole.len() / 2]));
    assert_eq!(fresh.preferences(), &Preferences::default());
    fresh.start().unwrap();
}

#[test]
fn replayed_voices_keep_their_gain() {
    let mut player = player();
    player.start().unwrap();
    player.advance().unwrap();
    let voice = player.backlog().pop().unwrap().voice.unwrap();
    let audio = player.replay_voice(voice);
    assert!(matches!(audio[..], [AudioCommand::PlayVoice { gain, .. }] if gain == 1.5));
}

trait Shown {
    fn into_shown(self) -> Self;
}

impl Shown for kuroko_vm::View {
    /// A step leaves out the staging inside the line.
    fn into_shown(mut self) -> Self {
        if let Beat::Line(line) = &mut self.beat {
            line.cues.clear();
        }
        self
    }
}

trait InterruptKind {
    fn interrupt_kind(&mut self) -> &'static str;
}

impl InterruptKind for kuroko_runtime::Player {
    fn interrupt_kind(&mut self) -> &'static str {
        match self.interrupt() {
            Click::Snapped { .. } => "snapped",
            Click::Settled => "settled",
            Click::Locked => "locked",
        }
    }
}

#[test]
fn skipping_passes_what_was_read_and_stops_at_the_rest() {
    let voice = "assets/audio/voice/ren_001.ogg";
    let mut player = player();
    player.start().unwrap();
    let step = player.skip_ahead().unwrap();
    assert!(!step.instant, "the line is new");
    assert!(plays(&step.frame.audio, voice));
    player.advance().unwrap();

    player.start().unwrap();
    let step = player.skip_ahead().unwrap();
    assert!(step.instant && step.frame.last, "the line was read");
    assert!(!plays(&step.frame.audio, voice));
    assert_eq!(player.interrupt_kind(), "settled");
    let step = player.skip_ahead().unwrap();
    assert!(matches!(step.view.beat, Beat::Choice(_)) && !step.instant);

    let mut hasty = crate::player();
    hasty.set_preferences(Preferences {
        skip_unread: true,
        ..Preferences::default()
    });
    hasty.start().unwrap();
    assert!(hasty.skip_ahead().unwrap().instant);
}
