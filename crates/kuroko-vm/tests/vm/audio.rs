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
                loop_end: Some(60.0)
            },
            AudioCommand::PlayBgs {
                id: key("rain"),
                key: key("rain_loop"),
                path: None,
                fade_ms: 2000,
                volume: 1.0
            },
            AudioCommand::PlaySe {
                key: key("bell"),
                path: None,
                volume: 0.3,
                rate: 1.2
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
