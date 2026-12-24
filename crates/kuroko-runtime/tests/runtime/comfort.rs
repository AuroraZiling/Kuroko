//! What makes reading comfortable: saves the game makes by itself, going from
//! menu to menu, the music room and the interface's sounds.

use kuroko_runtime::{Game, InterfaceSound, Player, RemoteCommand};
use kuroko_vm::{AudioCommand, Beat, Preferences, VmError};
use serde_json::json;

use crate::{MANIFEST, player, source};

/// The keys of the music that commands start; an empty one ends it.
fn music(audio: &[AudioCommand]) -> Vec<&str> {
    let keys = audio.iter().filter_map(|command| match command {
        AudioCommand::PlayBgm { key, .. } => Some(key.as_str()),
        AudioCommand::StopBgm { .. } => Some(""),
        _ => None,
    });
    keys.collect()
}

/// A story of two scenes, whose first ends with a pause.
fn two_scenes() -> Player {
    let first = "---\nid: ch01\n---\n\n## start\nOne.\n\nTwo.\n\n@jump ch02#start\n";
    let second = "---\nid: ch02\n---\n\n## start\n@wait 1s\n\nThree.\n\nFour.\n\n@choice\n- A -> @jump #end\n- B -> @jump #end\n\n## end\nFive.\n\n@ending done\n";
    let source = source()
        .with("scenes/ch01.scene.md", first)
        .with("scenes/ch02.scene.md", second);
    Player::new(Game::from_source(&source).unwrap())
}

#[test]
fn the_game_saves_at_menus_and_new_scenes() {
    let mut player = two_scenes();
    let step = player.start().unwrap();
    assert!(!step.autosave, "a new game has nothing to lose");
    assert_eq!(player.autosave(1), None);
    assert!(!player.advance().unwrap().autosave, "a line like any other");
    // The pause is on the way: a save there would be in the scene before.
    let step = player.advance().unwrap();
    assert!(matches!(step.view.beat, Beat::Wait(_)) && !step.autosave);
    assert!(player.advance().unwrap().autosave, "a new scene");
    let saved = player.autosave(2).expect("a save");
    assert_eq!(saved.save.beat.anchor.scene, "ch02");
    player.keep(&saved);
    assert_eq!(player.autosave(3), None, "the device has it");

    assert!(!player.advance().unwrap().autosave);
    // As when the window closes now.
    assert!(player.autosave(4).is_some());
    assert!(player.advance().unwrap().autosave, "a menu");
    let step = player.choose(0).unwrap();
    assert!(!step.autosave, "still the same scene");

    // Going back and loading are no news.
    assert!(!player.rollback(2).unwrap().autosave);
    assert!(!player.load(&saved).unwrap().autosave);
    assert_eq!(player.autosave(5), None);
    // Nor is what Studio does.
    player.advance().unwrap();
    let step = player.remote(RemoteCommand::Advance).unwrap().unwrap();
    assert!(matches!(step.view.beat, Beat::Choice(_)) && !step.autosave);

    player.set_preferences(Preferences {
        autosave: false,
        ..Preferences::default()
    });
    assert_eq!(player.autosave(6), None, "the player does not want it");
}

#[test]
fn a_player_goes_from_menu_to_menu() {
    let mut player = player();
    player.start().unwrap();
    assert!(matches!(
        player.previous_choice(),
        Err(VmError::NoEarlierChoice)
    ));
    player.advance().unwrap();
    assert!(player.advance().unwrap().autosave);
    let menu = player.autosave(1).unwrap();
    assert!(!player.is_last_choice(&menu));
    player.choose(0).unwrap();
    assert!(player.is_last_choice(&menu));
    let step = player.previous_choice().unwrap();
    assert!(step.instant && !step.autosave);
    assert!(matches!(step.view.beat, Beat::Choice(_)));

    // From the start, what was read leads to the menu in one step.
    player.start().unwrap();
    let step = player.next_choice().unwrap();
    assert!(matches!(step.view.beat, Beat::Choice(_)));
    assert!(step.instant && step.frame.last && step.autosave);
    assert_eq!(step.view.rollback, 2);
}

fn musical(extra: &str) -> Player {
    let manifest = MANIFEST.replace("\"entry_scene\"", &format!("{extra}\n  \"entry_scene\""));
    let source = source().with("kuroko.json", manifest);
    Player::new(Game::from_source(&source).unwrap())
}

#[test]
fn the_music_room_has_what_was_heard() {
    let mut player = player();
    let names = |player: &Player| -> Vec<_> {
        let gallery = player.gallery();
        let entries = gallery.music.into_iter();
        entries.map(|entry| (entry.key, entry.title)).collect()
    };
    let title = ("title".to_owned(), "Tea".to_owned());
    assert_eq!(names(&player), std::slice::from_ref(&title));
    assert_eq!(player.gallery().music_count, 2);
    assert_eq!(player.play_music(Some("calm")), [], "not heard yet");
    player.start().unwrap();
    let calm = ("calm".to_owned(), "calm".to_owned());
    assert_eq!(names(&player), [title, calm]);

    let told = r#""music": {
        "calm": { "title": "Rain", "composer": "Ren", "order": 1 },
        "title": { "hidden": true } },"#;
    let mut player = musical(told);
    assert_eq!(player.gallery().music, []);
    player.start().unwrap();
    let gallery = player.gallery();
    assert_eq!(gallery.music_count, 1);
    assert_eq!(gallery.music[0].title, "Rain");
    assert_eq!(gallery.music[0].composer.as_deref(), Some("Ren"));
}

#[test]
fn the_music_room_gives_back_the_usual_music() {
    let mut player = player();
    player.start().unwrap();
    let stage = player.vm().snapshot();

    // Over the title screen.
    player.title();
    assert_eq!(player.play_music(None), [], "nothing was played");
    assert_eq!(music(&player.play_music(Some("calm"))), ["calm"]);
    assert_eq!(music(&player.play_music(None)), ["title"]);
    assert_eq!(player.play_music(None), []);

    // Over the story, which does not know of it.
    player.play_music(Some("calm"));
    let step = player.start().unwrap();
    assert_eq!(music(&step.frame.audio), ["calm"]);
    assert_eq!(music(&player.play_music(Some("title"))), ["title"]);
    assert_eq!(player.vm().snapshot(), stage);
    assert_eq!(music(&player.play_music(None)), ["calm"]);
    // A step gives it back too, as when Studio takes the player along.
    player.play_music(Some("title"));
    let step = player.advance().unwrap();
    assert_eq!(music(&step.frame.audio), ["calm"]);
    assert_eq!(player.play_music(None), []);
}

#[test]
fn a_story_without_music_ends_that_of_the_room() {
    let source = source().with(
        "scenes/ch01.scene.md",
        "## start\n@bgm calm\nOne.\n\n@stop bgm\nTwo.\n\nThree.\n\n@ending done\n",
    );
    let mut player = Player::new(Game::from_source(&source).unwrap());
    player.start().unwrap();
    player.advance().unwrap();
    assert_eq!(music(&player.play_music(Some("calm"))), ["calm"]);
    assert_eq!(music(&player.play_music(None)), [""]);
}

#[test]
fn pictures_of_a_group_share_a_place() {
    let groups =
        r#""gallery": { "groups": [{ "title": "Smiles", "cgs": ["grin", "smile", "nope"] }] },"#;
    let scene = "## start\n@cg tea \"Tea\"\nOne.\n\n@cg smile \"A\"\nTwo.\n\n@cg grin \"B\"\nThree.\n\n@cg rain \"Rain\"\nFour.\n\n@ending done\n";
    let source = source()
        .with(
            "kuroko.json",
            MANIFEST.replace("\"entry_scene\"", &format!("{groups}\n  \"entry_scene\"")),
        )
        .with("scenes/ch01.scene.md", scene);
    let mut player = Player::new(Game::from_source(&source).unwrap());
    let layout = |player: &Player| -> Vec<_> {
        let groups = player.gallery().groups.into_iter();
        groups.map(|group| (group.title, group.images)).collect()
    };
    let expected = |title: Option<&str>| {
        vec![
            (None, vec![0]),
            (title.map(str::to_owned), vec![2, 1]),
            (None, vec![3]),
        ]
    };
    assert_eq!(layout(&player), expected(None), "its title is a secret");
    player.start().unwrap();
    player.advance().unwrap();
    assert_eq!(layout(&player), expected(Some("Smiles")));
    let images = player.gallery().images;
    assert!(images[1].unlocked && !images[2].unlocked && images[2].path.is_none());
}

#[test]
fn the_interface_is_silent_unless_the_theme_has_sounds() {
    let mut player = player();
    assert_eq!(player.interface_sound(InterfaceSound::Press), []);

    let theme = r#"{ "sounds": { "press": "ui/press", "open": "ui/none" } }"#;
    let source = source()
        .with("theme.json", theme)
        .with_asset("assets/audio/se/ui/press.ogg");
    let mut player = Player::new(Game::from_source(&source).unwrap());
    let press = player.interface_sound(InterfaceSound::Press);
    assert_eq!(
        json!(press),
        json!([{ "op": "play_interface", "path": "assets/audio/se/ui/press.ogg" }])
    );
    // One without a file is silent, as every missing sound is.
    assert_eq!(player.interface_sound(InterfaceSound::Open), []);
}

#[test]
fn settings_are_held_to_their_range() {
    let mut player = player();
    player.set_preferences(Preferences {
        text_scale: 40.0,
        box_opacity: -1.0,
        interface_volume: 3.0,
        ..Preferences::default()
    });
    let kept = player.preferences();
    assert_eq!(
        (kept.text_scale, kept.box_opacity, kept.interface_volume),
        (2.0, 0.0, 1.0)
    );
    assert_eq!(player.audio_config().interface, 1.0);
}
