use kuroko_script::ast::Tone;
use kuroko_vm::{AudioCommand, Transition};

use crate::started;

fn audio(transition: &Transition) -> Vec<AudioCommand> {
    transition
        .frames
        .iter()
        .flat_map(|frame| frame.audio.clone())
        .collect()
}

/// Leaves out what every step starts with.
fn staged(transition: &Transition) -> Vec<AudioCommand> {
    let mut audio = audio(transition);
    audio.retain(|c| {
        !matches!(
            c,
            AudioCommand::Advance | AudioCommand::StopVoice { fade_ms: 80 }
        )
    });
    audio
}

fn bgm(key: &str, fade_ms: u32) -> AudioCommand {
    AudioCommand::PlayBgm {
        key: key.to_owned(),
        path: Some(format!("assets/audio/bgm/{key}.ogg")),
        fade_ms,
        volume: 1.0,
        loop_start: None,
        loop_end: None,
        tone: Tone::default(),
        next: None,
    }
}

#[test]
fn every_bus_has_its_commands() {
    let (mut vm, transition) = started(
        "@bgm theme volume=0.5 loop_start=1.5 loop_end=60\n@bgs rain rain_loop fade=2s\n@se bell volume=0.3 rate=1.2\n**Rin** (voice=rin/001): One.\n\n@bgm sad\n@stop bgs:rain fade=1s\n@stop voice\nTwo.\n\n@stop all\nThree.\n",
    );
    let key = str::to_owned;
    assert_eq!(
        staged(&transition),
        [
            AudioCommand::PlayBgm {
                key: key("theme"),
                path: Some(key("assets/audio/bgm/theme.ogg")),
                fade_ms: 0,
                volume: 0.5,
                loop_start: Some(1.5),
                loop_end: Some(60.0),
                tone: Tone::default(),
                next: None,
            },
            AudioCommand::PlayBgs {
                id: key("rain"),
                key: key("rain_loop"),
                path: None,
                fade_ms: 2000,
                volume: 1.0,
                tone: Tone::default(),
            },
            AudioCommand::PlaySe {
                key: key("bell"),
                path: None,
                volume: 0.3,
                rate: 1.2,
                tone: Tone::default(),
                repeat: None,
            },
            AudioCommand::PlayVoice {
                key: key("rin/001"),
                path: None,
                character: Some(key("rin")),
                gain: 0.8
            },
        ]
    );
    vm.skip();
    let transition = vm.step_advance().unwrap();
    assert_eq!(audio(&transition)[0], AudioCommand::Advance);
    assert_eq!(
        staged(&transition),
        [
            bgm("sad", 500),
            AudioCommand::StopBgs {
                id: Some(key("rain")),
                fade_ms: 1000
            },
            AudioCommand::StopVoice { fade_ms: 500 },
        ]
    );
    vm.skip();
    let transition = vm.step_advance().unwrap();
    assert_eq!(
        staged(&transition),
        [AudioCommand::StopAll { fade_ms: 500 }]
    );
    assert_eq!(vm.stage().bgm, None);
    assert_eq!(vm.persistent().heard_bgm.len(), 2);
}

#[test]
fn going_back_only_changes_what_differs() {
    let (mut vm, _) = started(
        "@bgm theme\n@bgs a wind\nOne.\n\n@se bell\nTwo.\n\n@bgm sad\n@bgs b rain\nThree.\n\n@stop all\nFour.\n",
    );
    for _ in 0..3 {
        vm.step_advance().unwrap();
    }
    let play = |id: &str, key: &str| AudioCommand::PlayBgs {
        id: id.to_owned(),
        key: key.to_owned(),
        path: None,
        fade_ms: 300,
        volume: 1.0,
        tone: Tone::default(),
    };
    assert_eq!(
        staged(&vm.rollback(1).unwrap()),
        [bgm("sad", 300), play("a", "wind"), play("b", "rain")]
    );
    assert_eq!(
        staged(&vm.rollback(1).unwrap()),
        [
            bgm("theme", 300),
            AudioCommand::StopBgs {
                id: Some("b".to_owned()),
                fade_ms: 300
            }
        ]
    );
    // The music plays on, and sound effects are not repeated.
    assert_eq!(staged(&vm.rollback(1).unwrap()), []);
}

#[test]
fn sounds_have_a_side_go_on_and_follow_one_another() {
    let (mut vm, transition) = started(
        "@bgm theme next=sad loop_start=2 lowpass=800\n@se clock loop pan=-0.5 fade=1s\n@se bell pan=1\nOne.\n\n@stop se:clock fade=2s\nTwo.\n\n@se clock loop\n@stop se\nThree.\n",
    );
    let json = |audio: &[AudioCommand]| {
        let text = |command| serde_json::to_string(command).unwrap();
        audio.iter().map(text).collect::<Vec<_>>().join("\n")
    };
    let first = json(&staged(&transition));
    for says in [
        r#""tone":{"lowpass":800.0},"next":{"key":"sad","path":"assets/audio/bgm/sad.ogg"}"#,
        r#""tone":{"pan":-0.5},"repeat":1000"#,
        r#""tone":{"pan":1.0}}"#,
    ] {
        assert!(first.contains(says), "{says}\n{first}");
    }
    // What follows was heard, too, and the music room has both.
    assert_eq!(vm.persistent().heard_bgm.len(), 2);
    let music = vm.story().music().iter();
    let music: Vec<_> = music.map(|piece| (&*piece.key, piece.loop_start)).collect();
    assert_eq!(music, [("theme", None), ("sad", Some(2.0))]);

    let clock = |key: Option<&str>, fade_ms| AudioCommand::StopSe {
        key: key.map(str::to_owned),
        fade_ms,
    };
    vm.skip();
    let second = vm.step_advance().unwrap();
    assert_eq!(staged(&second), [clock(Some("clock"), 2000)]);
    let back = json(&staged(&vm.rollback(1).unwrap()));
    assert!(
        back.contains(r#""key":"clock""#) && back.contains(r#""repeat":300"#),
        "{back}"
    );
    vm.step_advance().unwrap();
    let third = staged(&vm.step_advance().unwrap());
    assert_eq!(third.last(), Some(&clock(None, 500)));
    assert!(vm.stage().se.is_empty());
}
