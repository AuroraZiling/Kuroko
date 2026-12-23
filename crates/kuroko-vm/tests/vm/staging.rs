use kuroko_project::AssetKind;
use kuroko_vm::{PersistentStore, StageCue, StageSnapshot, Vm};

use crate::started;

/// `id x scale brightness z` of every character.
fn characters(snapshot: &StageSnapshot) -> Vec<(String, f64, f64, f64, usize)> {
    let character =
        |c: &kuroko_vm::CharacterSnapshot| (c.id.clone(), c.x, c.scale, c.brightness, c.z);
    snapshot.characters.iter().map(character).collect()
}

fn who(id: &str, x: f64, scale: f64, brightness: f64, z: usize) -> (String, f64, f64, f64, usize) {
    (id.to_owned(), x, scale, brightness, z)
}

#[test]
fn characters_spread_and_the_speaker_stands_out() {
    let (mut vm, _) = started(
        "@show rin\nOne.\n\n@show sora\n**Rin** (shy): Two.\n\n**Sora**: Three.\n\nFour.\n\n**Someone**: Five.\n",
    );
    assert_eq!(characters(&vm.snapshot()), [who("rin", 0.5, 1.5, 1.0, 0)]);
    vm.step_advance().unwrap();
    assert_eq!(
        characters(&vm.snapshot()),
        [
            who("rin", 0.3, 1.53, 1.0, 1),
            who("sora", 0.7, 1.0, 0.72, 0)
        ]
    );
    let rin = &vm.snapshot().characters[0];
    assert_eq!(
        (rin.expression.as_str(), rin.placeholder.as_deref()),
        ("shy", Some("Blushing"))
    );
    assert!(rin.layers.is_empty() && rin.speaking);
    vm.step_advance().unwrap();
    assert_eq!(
        characters(&vm.snapshot()),
        [
            who("rin", 0.3, 1.5, 0.72, 0),
            who("sora", 0.7, 1.02, 1.0, 1)
        ]
    );
    for _ in 0..2 {
        vm.step_advance().unwrap();
        let bright = vm
            .snapshot()
            .characters
            .iter()
            .all(|c| c.brightness == 1.0 && !c.speaking);
        assert!(bright);
    }
}

#[test]
fn wait_splits_staging_into_steps() {
    let (_, transition) = started(
        "@bg roof transition=fade_black(0.8s) wait\n@show rin enter=pop(0.2s)\n@show sora\n@move rin at=(0.25,0.9) duration=1s ease=spring wait\nHi.\n",
    );
    let holds: Vec<_> = transition
        .frames
        .iter()
        .map(|frame| frame.hold_ms)
        .collect();
    assert_eq!(holds, [800, 1000, 0]);
    let [first, second, last] = &transition.frames[..] else {
        panic!()
    };
    assert_eq!(
        first.cues,
        [StageCue::Backdrop {
            mask: None,
            transition: "fade_black".to_owned(),
            duration_ms: 800
        }]
    );
    assert!(first.snapshot.characters.is_empty());
    assert_eq!(
        second.cues,
        [
            StageCue::Enter {
                character: "rin".to_owned(),
                animation: "pop".to_owned(),
                duration_ms: 200
            },
            StageCue::Enter {
                character: "sora".to_owned(),
                animation: "fade".to_owned(),
                duration_ms: 300
            },
            StageCue::Move {
                character: "rin".to_owned(),
                duration_ms: 1000,
                ease: "spring".to_owned()
            },
        ]
    );
    assert_eq!(
        (
            second.snapshot.characters[0].x,
            second.snapshot.characters[0].y
        ),
        (0.25, 0.9)
    );
    assert_eq!(last.snapshot, second.snapshot);
}

#[test]
fn a_transition_follows_a_mask_and_dissolves_without_one() {
    let scene = |mask: &str| format!("@bg roof transition=rule(\"{mask}\", 1.2s)\nHi.\n");
    let cue = |transition: &str, mask: Option<&str>| StageCue::Backdrop {
        transition: transition.to_owned(),
        mask: mask.map(str::to_owned),
        duration_ms: 1200,
    };
    let clock = "assets/masks/clock.png";
    let (_, transition) = started(&scene("masks/clock.png"));
    assert_eq!(transition.frames[0].cues, [cue("rule", Some(clock))]);
    let (_, transition) = started(&scene("gone"));
    assert_eq!(transition.frames[0].cues, [cue("dissolve", None)]);
    // What says nothing of a mask is as it was before there were any.
    let json = serde_json::to_string(&transition.frames[0].cues).unwrap();
    assert!(!json.contains("mask"), "{json}");

    let vm = Vm::new(crate::story(&scene("clock")), PersistentStore::default());
    assert_eq!(vm.upcoming_assets(), ["assets/bg/roof.png", clock]);
}

#[test]
fn leaving_characters_are_part_of_the_cue() {
    let (mut vm, _) = started(
        "@show rin\n@show sora\n**Rin**: One.\n\n@hide rin exit=slide_left(0.5s)\nTwo.\n\n@hide all\nThree.\n",
    );
    let transition = vm.step_advance().unwrap();
    let [
        StageCue::Exit {
            character,
            animation,
            duration_ms,
        },
    ] = &transition.frames[0].cues[..]
    else {
        panic!()
    };
    assert_eq!(
        (
            character.id.as_str(),
            character.x,
            animation.as_str(),
            *duration_ms
        ),
        ("rin", 0.3, "slide_left", 500)
    );
    assert_eq!(characters(&vm.snapshot()), [who("sora", 0.5, 1.0, 1.0, 0)]);
    vm.step_advance().unwrap();
    assert!(vm.snapshot().characters.is_empty());
}

#[test]
fn a_cg_covers_the_characters_until_the_next_background() {
    let (mut vm, _) = started(
        "@bg roof\n@show rin\nOne.\n\n@cg kiss \"A kiss\"\nTwo.\n\n@show sora\nThree.\n\n@cg secret unlock=false\nFour.\n\n@bg roof\nFive.\n",
    );
    vm.step_advance().unwrap();
    let backdrop = vm.snapshot().backdrop.unwrap();
    assert_eq!(
        (backdrop.kind, backdrop.key.as_str(), backdrop.path),
        (AssetKind::Cg, "kiss", None)
    );
    assert!(vm.snapshot().characters.is_empty());
    vm.step_advance().unwrap();
    assert_eq!(characters(&vm.snapshot()), [who("sora", 0.5, 1.0, 1.0, 0)]);
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    let snapshot = vm.snapshot();
    assert_eq!(
        snapshot.backdrop.unwrap().path.as_deref(),
        Some("assets/bg/roof.png")
    );
    assert_eq!(snapshot.characters.len(), 2);
    assert_eq!(
        vm.persistent().unlocked_cgs.iter().collect::<Vec<_>>(),
        ["kiss"]
    );
    assert_eq!(
        vm.story()
            .gallery()
            .iter()
            .map(|image| image.key.as_str())
            .collect::<Vec<_>>(),
        ["kiss"]
    );
}

#[test]
fn camera_and_effects() {
    let (mut vm, transition) = started(
        "@camera zoom=1.5 pan=(0.1,-0.2) shake=0.8(0.4s) duration=1s\n@fx sepia intensity=0.5\n@fx flash\n@fx glitch duration=0.2s\nOne.\n\n@camera reset\n@fx sepia clear duration=1s\n@fx blur clear\nTwo.\n",
    );
    let snapshot = &transition.frames[0].snapshot;
    assert_eq!(
        (snapshot.camera.zoom, snapshot.camera.x, snapshot.camera.y),
        (1.5, 0.1, -0.2)
    );
    let effects: Vec<_> = snapshot
        .effects
        .iter()
        .map(|e| (e.name.as_str(), e.intensity))
        .collect();
    assert_eq!(effects, [("sepia", 0.5)]);
    assert_eq!(
        transition.frames[0].cues,
        [
            StageCue::Camera { duration_ms: 1000 },
            StageCue::Shake {
                intensity: 0.8,
                duration_ms: 400
            },
            StageCue::Effect {
                name: "sepia".to_owned(),
                duration_ms: 400
            },
            StageCue::Burst {
                name: "flash".to_owned(),
                intensity: 1.0,
                duration_ms: 400
            },
            StageCue::Burst {
                name: "glitch".to_owned(),
                intensity: 1.0,
                duration_ms: 200
            },
        ]
    );
    let transition = vm.step_advance().unwrap();
    assert!(transition.frames[0].snapshot.effects.is_empty());
    assert_eq!(transition.frames[0].snapshot.camera.zoom, 1.0);
    assert_eq!(
        transition.frames[0].cues,
        [
            StageCue::Camera { duration_ms: 600 },
            StageCue::Effect {
                name: "sepia".to_owned(),
                duration_ms: 1000
            },
        ]
    );
}

#[test]
fn a_shown_character_keeps_what_is_not_mentioned() {
    let (mut vm, _) = started(
        "@show rin/shy at=left scale=2 flip=true z=5\nOne.\n\n@show rin/normal\nTwo.\n\n@move rin scale=1\nThree.\n",
    );
    let transition = vm.step_advance().unwrap();
    assert!(transition.frames[0].cues.is_empty());
    let rin = &vm.snapshot().characters[0];
    assert_eq!(
        (rin.expression.as_str(), rin.x, rin.scale, rin.flip),
        ("normal", 0.25, 3.0, true)
    );
    vm.step_advance().unwrap();
    let rin = &vm.snapshot().characters[0];
    assert_eq!((rin.x, rin.scale), (0.25, 1.5));
}

#[test]
fn the_files_of_the_next_beats_are_known_ahead() {
    let scene = "@bg roof\nHi.\n\n@choice\n- A -> @jump #a\n- B -> @jump #b\n\n## a\n@show rin\nA.\n\n## b\n@bgm sad\n**Sora** (calm): B.\n";
    let vm = Vm::new(crate::story(scene), PersistentStore::default());
    let all = [
        "assets/bg/roof.png",
        "assets/chars/rin_normal.png",
        "assets/audio/bgm/sad.ogg",
        "assets/chars/sora_calm.png",
    ];
    assert_eq!(vm.upcoming_assets(), all, "before the story starts");
    let (mut vm, _) = started(scene);
    vm.step_advance().unwrap();
    vm.choose(0).unwrap();
    assert!(!vm.upcoming_assets().contains(&all[0].to_owned()));
}

#[test]
fn files_are_loaded_five_beats_ahead_on_every_way() {
    // Three lines, a menu, and then a way of its own for each option.
    let scene = "One.\n\nTwo.\n\nThree.\n\n@choice\n- A -> @jump #a\n- B -> @jump #b\n\n\
        ## a\n@if met\n@show rin\n@endif\nFive.\n\n@bgm theme\nSix.\n\n@bg roof\nSeven.\n\n@jump #a\n\n\
        ## b\n@bgm sad\nFive.\n\n@ending done\n";
    let (mut vm, _) = started(scene);
    let [rin, sad, theme, roof] = [
        "assets/chars/rin_normal.png",
        "assets/audio/bgm/sad.ogg",
        "assets/audio/bgm/theme.ogg",
        "assets/bg/roof.png",
    ];
    // At the first line: both ways, and the nearer beats first.
    assert_eq!(vm.upcoming_assets(), [rin, sad, theme]);
    vm.step_advance().unwrap();
    assert_eq!(vm.upcoming_assets(), [rin, sad, theme, roof]);
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    // Past the menu only the way that was chosen counts.
    vm.choose(1).unwrap();
    assert!(vm.upcoming_assets().is_empty());
}
