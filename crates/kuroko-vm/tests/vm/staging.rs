use kuroko_project::{AssetKind, Key, MotionEnd};
use kuroko_vm::{Blend, Camera, PersistentStore, SaveInfo, StageCue, StageSnapshot, Vm};

use crate::{source, started, story_of};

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

/// Rin with two outfits and two poses, and a file for some of them.
fn dressed(scene: &str) -> Vm {
    let card = "id: rin\nname: Rin\noutfits: [casual, uniform]\nposes: [stand, lean]\nexpressions:\n  \
        normal: \"assets/chars/{outfit}_{pose}.png\"\n  smile: \"assets/chars/{outfit}_{pose}_smile.png\"\n";
    let source = [
        "casual_stand",
        "uniform_stand",
        "uniform_lean",
        "uniform_lean_smile",
    ]
    .into_iter()
    .fold(crate::source(scene), |source, file| {
        source.with_asset(format!("assets/chars/{file}.png"))
    });
    let manifest = crate::MANIFEST.replace(
        "\"variables\": {",
        "\"variables\": { \"mood\": { \"type\": \"string\", \"default\": \"normal\" }, \"wear\": { \"type\": \"string\", \"default\": \"\" },",
    );
    let source = source
        .with("kuroko.json", manifest)
        .with("characters/rin.yaml", card);
    let story = crate::story_of(&source);
    Vm::new(story, PersistentStore::default())
}

#[test]
fn an_outfit_stays_on_and_a_pose_goes_with_them() {
    let mut vm = dressed(
        "@show rin\nOne.\n\n@show rin outfit=uniform pose=lean\n**Rin** (smile): Two.\n\n@hide rin\nThree.\n\n@show rin\nFour.\n\n@show rin/smile outfit=casual\nFive.\n",
    );
    vm.start().unwrap();
    let mut looks = Vec::new();
    for beat in 0..5 {
        if beat > 0 {
            vm.step_advance().unwrap();
        }
        for rin in vm.snapshot().characters {
            looks.push((rin.outfit, rin.pose, rin.layers.join(" ")));
        }
    }
    let look = |outfit: &str, pose: &str, layers: &str| {
        (
            Some(outfit.to_owned()),
            Some(pose.to_owned()),
            layers.to_owned(),
        )
    };
    assert_eq!(
        looks,
        [
            look("casual", "stand", "assets/chars/casual_stand.png"),
            look("uniform", "lean", "assets/chars/uniform_lean_smile.png"),
            look("uniform", "stand", "assets/chars/uniform_stand.png"),
            // There is no such picture: a placeholder stands in.
            look("casual", "stand", ""),
        ]
    );
}

#[test]
fn pictures_are_loaded_ahead_for_what_a_character_will_wear() {
    let vm = dressed(
        "@show rin outfit=uniform pose=lean\n**Rin** (smile): Hi.\n\n@prop letter\nThere.\n",
    );
    assert_eq!(
        vm.upcoming_assets(),
        [
            "assets/chars/uniform_lean.png",
            "assets/chars/uniform_lean_smile.png"
        ]
    );
}

#[test]
fn variables_choose_what_is_staged() {
    let scene = "@set wear = \"uniform\"\n@set love = 3\n@bg {{wear}}_{{love}}\n\
        @show rin/{{mood}} outfit={{wear}}\nOne.\n\n\
        @set mood = \"smile\"\n@set wear = \"casual\"\n@prop {{wear}} size=0.2\n\
        **Rin** ({{mood}}): Two{do: @show rin pose=lean outfit={{wear}}}.\n\n\
        @prop {{wear}} clear\n@show rin/{{gone}}\nThree.\n";
    let mut vm = dressed(scene);
    vm.start().unwrap();
    let first = vm.snapshot();
    assert_eq!(first.backdrop.unwrap().key, "uniform_3");
    let rin = &first.characters[0];
    assert_eq!(
        (rin.expression.as_str(), rin.outfit.as_deref()),
        ("normal", Some("uniform"))
    );

    let transition = vm.step_advance().unwrap();
    let second = &transition.frames[0].snapshot;
    assert_eq!(second.characters[0].expression, "smile");
    assert_eq!(second.characters[0].outfit.as_deref(), Some("uniform"));
    assert_eq!(second.props[0].id, "prop:casual");
    let settled = vm.snapshot().characters.remove(0);
    assert_eq!(settled.outfit.as_deref(), Some("casual"));

    vm.step_advance().unwrap();
    let third = vm.snapshot();
    assert!(third.props.is_empty());
    // Not a variable of the game: what is written stays, and a placeholder says so.
    assert_eq!(third.characters[0].expression, "{{gone}}");
}

#[test]
fn a_gallery_has_every_picture_a_variable_can_choose() {
    let source = crate::source("@cg kiss_{{name}} \"A kiss\"\nOne.\n\n@cg kiss_rin\nTwo.\n")
        .with_asset("assets/cg/kiss_rin.png")
        .with_asset("assets/cg/kiss_sora.webp")
        .with_asset("assets/bg/kiss_of_the_sun.png");
    let story = crate::story_of(&source);
    let images: Vec<_> = story
        .gallery()
        .iter()
        .map(|image| (image.key.as_str(), image.path.as_deref()))
        .collect();
    assert_eq!(
        images,
        [
            ("kiss_rin", Some("assets/cg/kiss_rin.png")),
            ("kiss_sora", Some("assets/cg/kiss_sora.webp")),
        ]
    );
}

#[test]
fn a_card_without_outfits_tells_of_none() {
    let (vm, _) = started("@show rin outfit=uniform\nHi.\n");
    let rin = &vm.snapshot().characters[0];
    assert_eq!((rin.outfit.as_ref(), rin.pose.as_ref()), (None, None));
    assert_eq!(rin.layers, ["assets/chars/rin_normal.png"]);
    let json = serde_json::to_string(&vm.snapshot()).unwrap();
    for word in ["outfit", "pose", "prop"] {
        assert!(!json.contains(word), "{word} in {json}");
    }
}

#[test]
fn props_come_on_move_and_leave() {
    let (mut vm, first) = started(
        "@show rin\n@prop lantern \"A paper lantern\" at=(0.4, 0.7) size=0.45\n@prop letter z=-1\nOne.\n\n\
         @prop lantern at=left duration=1s ease=spring wait\n@prop letter flip=true\nTwo.\n\n\
         @cg kiss\nThree.\n\n@bg roof\nFour.\n\n@prop letter clear exit=slide_up(0.2s)\nFive.\n\n@prop all clear\nSix.\n",
    );
    let props = |vm: &Vm| {
        let prop = |p: &kuroko_vm::CharacterSnapshot| (p.id.clone(), p.x, p.y, p.scale, p.z);
        vm.snapshot().props.iter().map(prop).collect::<Vec<_>>()
    };
    let enter = |id: &str| StageCue::Enter {
        character: id.to_owned(),
        animation: "fade".to_owned(),
        duration_ms: 300,
    };
    assert_eq!(
        first.frames[0].cues,
        [enter("rin"), enter("prop:lantern"), enter("prop:letter")]
    );
    assert_eq!(
        props(&vm),
        [
            ("prop:lantern".to_owned(), 0.4, 0.7, 0.5, 2),
            ("prop:letter".to_owned(), 0.5, 0.4, 0.3 / 0.9, 0),
        ]
    );
    let scene = vm.snapshot();
    assert_eq!(scene.characters[0].z, 1);
    let lantern = &scene.props[0];
    assert!(lantern.prop && lantern.layers.is_empty());
    assert_eq!(lantern.placeholder.as_deref(), Some("A paper lantern"));

    let moved = vm.step_advance().unwrap();
    assert_eq!(
        moved.frames[0].cues,
        [StageCue::Move {
            character: "prop:lantern".to_owned(),
            duration_ms: 1000,
            ease: "spring".to_owned()
        }]
    );
    assert_eq!(moved.frames[0].hold_ms, 1000);
    assert_eq!((props(&vm)[0].1, props(&vm)[0].2), (0.25, 0.4));
    assert!(vm.snapshot().props[1].flip);

    vm.step_advance().unwrap();
    assert!(props(&vm).is_empty(), "a CG covers them");
    vm.step_advance().unwrap();
    assert_eq!(props(&vm).len(), 2);

    let left = vm.step_advance().unwrap();
    let [
        StageCue::Exit {
            character,
            animation,
            duration_ms,
        },
    ] = &left.frames[0].cues[..]
    else {
        panic!("{:?}", left.frames[0].cues)
    };
    assert_eq!(
        (character.id.as_str(), animation.as_str(), *duration_ms),
        ("prop:letter", "slide_up", 200)
    );
    vm.step_advance().unwrap();
    assert!(props(&vm).is_empty());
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
        "@camera zoom=1.5 pan=(0.1,-0.2) roll=3 shake=0.8(0.4s) duration=1s\n@fx sepia intensity=0.5\n@fx flash\n@fx glitch duration=0.2s\nOne.\n\n@camera reset\n@fx sepia clear duration=1s\n@fx blur clear\nTwo.\n",
    );
    let snapshot = &transition.frames[0].snapshot;
    assert_eq!(
        (snapshot.camera.zoom, snapshot.camera.x, snapshot.camera.y),
        (1.5, 0.1, -0.2)
    );
    assert_eq!(snapshot.camera.roll, 3.0);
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
                on: None,
                duration_ms: 400
            },
            StageCue::Burst {
                name: "flash".to_owned(),
                on: None,
                intensity: 1.0,
                duration_ms: 400
            },
            StageCue::Burst {
                name: "glitch".to_owned(),
                on: None,
                intensity: 1.0,
                duration_ms: 200
            },
        ]
    );
    let transition = vm.step_advance().unwrap();
    assert!(transition.frames[0].snapshot.effects.is_empty());
    assert_eq!(transition.frames[0].snapshot.camera, Camera::default());
    assert_eq!(
        transition.frames[0].cues,
        [
            StageCue::Camera { duration_ms: 600 },
            StageCue::Effect {
                name: "sepia".to_owned(),
                on: None,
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

/// A project with an animation that ends elsewhere, one that ends where it
/// began, and one that repeats.
fn animated(scene: &str) -> Vm {
    let source = source(scene)
        .with(
            "animations/fall.yaml",
            "ease: linear\ntracks:\n  y: [{ at: 0.5s, value: 0.2 }, { at: 1s, value: 0.1 }]\n  \
             scale: [{ at: 1s, value: 0.5 }]\n  rotate: [{ at: 1s, value: 90 }]\n  \
             opacity: [{ at: 1s, value: 0.5 }]\n  tint: [{ at: 1s, value: \"#808080\" }]\n",
        )
        .with(
            "animations/nod.yaml",
            "tracks: { y: [{ at: 0.2s, value: 0.02 }, { at: 0.4s, value: 0 }] }\n",
        )
        .with(
            "animations/sway.yaml",
            "loop: true\ntracks: { x: [{ at: 1s, value: 0.01 }, { at: 2s, value: 0 }] }\n",
        );
    Vm::new(story_of(&source), PersistentStore::default())
}

#[test]
fn an_animation_leaves_things_where_it_ends() {
    let mut vm = animated(
        "@show rin at=(0.5,0.8) opacity=0.8\n@show sora\n@animate rin fall wait\n@animate sora nod\n\
         @animate camera fall\nOne.\n\n@animate rin sway\n@animate camera sway\nTwo.\n\n\
         @animate rin stop\n@camera reset\nThree.\n",
    );
    let transition = vm.start().unwrap();
    let last = transition.frames.last().unwrap();
    let rin = &last
        .snapshot
        .characters
        .iter()
        .find(|c| c.id == "rin")
        .unwrap();
    assert_eq!((rin.x, rin.y, rin.scale), (0.5, 0.9, 0.75));
    assert_eq!((rin.rotate, rin.opacity), (90.0, 0.4));
    assert_eq!(rin.tint.unwrap().to_string(), "#808080");
    let cues = || transition.frames.iter().flat_map(|frame| &frame.cues);
    let of = |id: &str| {
        let found = cues().find_map(|cue| match cue {
            StageCue::Animate { on, keyframes } if on == id => Some(keyframes),
            _ => None,
        });
        found.unwrap()
    };
    // Against its end: the last keys change nothing, the opacity is what it is.
    let fall = of("rin");
    let values = |keys: &[Key<f64>]| keys.iter().map(|key| key.value).collect::<Vec<_>>();
    assert_eq!(values(&fall.y), [-0.1, 0.1, 0.0]);
    assert_eq!(values(&fall.scale), [2.0, 1.0]);
    assert_eq!(values(&fall.opacity), [0.8, 0.4]);
    // Who ends where they were stays in the formation.
    assert_eq!(of("sora").y.len(), 3);
    let sora = vm
        .stage()
        .characters
        .iter()
        .find(|c| c.id == "sora")
        .unwrap();
    assert_eq!(sora.at, None);
    let camera = vm.stage().camera;
    assert_eq!((camera.zoom, camera.roll), (0.5, 90.0));

    vm.step_advance().unwrap();
    let snapshot = vm.snapshot();
    let rin = snapshot.characters.iter().find(|c| c.id == "rin").unwrap();
    assert_eq!(rin.animation.as_ref().unwrap().name, "sway");
    assert!(snapshot.camera_animation.is_some());
    vm.step_advance().unwrap();
    let snapshot = vm.snapshot();
    assert!(snapshot.characters.iter().all(|c| c.animation.is_none()));
    assert!(snapshot.camera_animation.is_none());
}

#[test]
fn looks_and_effects_are_of_one_thing() {
    let (mut vm, transition) = started(
        "@show rin rotate=5 tint=#ffcc88 blend=screen\n@prop lamp at=center blend=add opacity=0.5\n\
         @fx sepia on=rin\n@fx flash on=prop:lamp\nOne.\n\n@move rin tint=none rotate=0\n\
         @fx sepia on=rin clear\n@fx blur on=sora\nTwo.\n",
    );
    let frame = &transition.frames[0];
    let rin = &frame.snapshot.characters[0];
    assert_eq!((rin.rotate, rin.blend), (5.0, Blend::Screen));
    assert_eq!(rin.effects.len(), 1);
    assert!(frame.snapshot.effects.is_empty());
    let lamp = &frame.snapshot.props[0];
    assert_eq!((lamp.opacity, lamp.blend), (0.5, Blend::Add));
    let on = frame.cues.iter().filter_map(|cue| match cue {
        StageCue::Effect { on, .. } | StageCue::Burst { on, .. } => on.as_deref(),
        _ => None,
    });
    assert_eq!(on.collect::<Vec<_>>(), ["rin", "prop:lamp"]);
    let next = vm.step_advance().unwrap();
    // Nobody called Sora is there.
    assert_eq!(next.notices.len(), 1);
    assert!(vm.stage().characters[0].look.tint.is_none());
    assert!(vm.snapshot().characters[0].effects.is_empty());
}

#[test]
fn a_model_does_what_the_card_says_and_is_saved() {
    let card = "id: rin\nname: Rin\nposes: [stand, wave]\nmodel:\n  file: assets/models/rin.inp\n  \
        idle: breathe\n  expressions:\n    smile: { motion: blush, end: stay, parameters: { Brow: 0.5 } }\n  \
        poses:\n    wave: wave\nexpressions:\n  normal: assets/chars/rin.png\n  smile:\n  angry:\n";
    let scene = "@show rin\nOne.\n\n@show rin/smile pose=wave\nTwo.\n\n@show rin/angry\nThree.\n";
    let source = crate::source(scene)
        .with("characters/rin.yaml", card)
        .with_asset("assets/models/rin.inp");
    let story = crate::story_of(&source);
    let mut vm = Vm::new(story.clone(), PersistentStore::default());
    assert_eq!(vm.upcoming_assets(), ["assets/models/rin.inp"]);
    vm.start().unwrap();
    let does = |vm: &Vm| {
        let rin = vm.snapshot().characters.remove(0);
        let model = rin.model.expect("a model");
        assert_eq!(
            (&model.file[..], model.idle.as_deref()),
            ("assets/models/rin.inp", Some("breathe"))
        );
        let motions = model
            .motions
            .into_iter()
            .map(|motion| (motion.name, motion.end));
        (motions.collect::<Vec<_>>(), model.parameters)
    };
    let motion = |name: &str, end: MotionEnd| (name.to_owned(), end);
    // Nothing on the card is for the expression: the model may know the word.
    assert_eq!(does(&vm).0, [motion("normal", MotionEnd::Rest)]);
    vm.step_advance().unwrap();
    let smiling = does(&vm);
    let both = [
        motion("wave", MotionEnd::Rest),
        motion("blush", MotionEnd::Stay),
    ];
    assert_eq!(smiling.0, both);
    assert_eq!(smiling.1.get("Brow"), Some(&0.5));

    let slot = vm.save(SaveInfo::default()).unwrap();
    vm.step_advance().unwrap();
    assert_ne!(does(&vm), smiling);
    let mut later = Vm::new(story, PersistentStore::default());
    later.load(&slot).unwrap();
    assert_eq!(does(&later), smiling);

    // Without its file there are the pictures.
    let (mut vm, _) = started("@show rin\nOne.\n");
    vm.start().unwrap();
    assert_eq!(vm.snapshot().characters[0].model, None);
}
