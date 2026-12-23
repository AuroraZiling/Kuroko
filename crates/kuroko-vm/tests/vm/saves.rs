use std::sync::Arc;

use kuroko_project::MatchLevel;
use kuroko_script::Value;
use kuroko_vm::{AudioCommand, Beat, Decision, PersistentStore, SaveInfo, SaveSlot, Vm, VmError};

use crate::{MANIFEST, RICH, go_on, int, source, started, story, story_of, text, vm};

fn save(vm: &Vm) -> SaveSlot {
    let slot = vm
        .save(SaveInfo {
            timestamp_ms: 7,
            thumbnail: Some("a.png".to_owned()),
        })
        .unwrap();
    // Every save goes through its file format.
    serde_json::from_str(&serde_json::to_string(&slot).unwrap()).unwrap()
}

#[test]
fn a_save_restores_every_beat_of_a_playthrough() {
    let mut vm = vm(RICH);
    vm.start().unwrap();
    for step in 0..40 {
        if vm.ending().is_some() {
            break;
        }
        if !matches!(vm.view().beat, Beat::Wait(_)) {
            let slot = save(&vm);
            let mut loaded = Vm::new(Arc::clone(vm.story()), vm.persistent().clone());
            let outcome = loaded.load(&slot).unwrap();
            assert!(outcome.transition.instant);
            assert_eq!(outcome.level, MatchLevel::Fingerprint);
            assert_eq!(loaded.snapshot(), vm.snapshot(), "step {step}");
            assert_eq!((loaded.vars(), loaded.stage()), (vm.vars(), vm.stage()));
            assert_eq!(loaded.view().page, vm.view().page);
            assert_eq!(loaded.decisions(), vm.decisions());
            assert_eq!(save(&loaded), slot);
            // Both go on alike.
            vm.skip();
            if let (Ok(a), Ok(b)) = (go_on(&mut vm.clone(), step), go_on(&mut loaded, step)) {
                assert_eq!(a.view, b.view);
                assert_eq!(a.frames, b.frames);
            }
        }
        go_on(&mut vm, step).unwrap();
    }
}

/// What a game kept before there were outfits, poses and props.
#[test]
fn a_save_of_before_still_loads() {
    let (mut vm, _) = crate::started("@show rin outfit=uniform pose=lean\n@prop letter\nOne.\n");
    let mut slot = serde_json::to_value(save(&vm)).unwrap();
    fn forget(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(fields) => {
                for name in ["outfits", "props", "pose", "outfit"] {
                    fields.remove(name);
                }
                fields.values_mut().for_each(forget);
            }
            serde_json::Value::Array(values) => values.iter_mut().for_each(forget),
            _ => {}
        }
    }
    forget(&mut slot);
    let slot: SaveSlot = serde_json::from_value(slot).unwrap();
    vm.load(&slot).unwrap();
    let stage = vm.snapshot();
    assert_eq!((stage.characters.len(), stage.props.len()), (1, 0));
}

#[test]
fn a_slot_describes_itself() {
    let (vm, _) = started(RICH);
    let slot = save(&vm);
    assert_eq!(
        (slot.format, slot.game.as_str(), slot.game_version.as_str()),
        (1, "com.example.test", "0.1.0")
    );
    assert_eq!(
        (slot.timestamp_ms, slot.thumbnail.as_deref()),
        (7, Some("a.png"))
    );
    assert_eq!(
        (slot.scene_title.as_str(), slot.label_title.as_deref()),
        ("The Rooftop", Some("Sunset"))
    );
    assert_eq!(slot.summary, "You came, Yuma. Good.");
}

#[test]
fn a_save_holds_the_last_32_beats_for_going_back() {
    let scene: String = (0..50).map(|i| format!("Line {i}.\n\n")).collect();
    let (mut vm, _) = started(&scene);
    for _ in 0..45 {
        vm.step_advance().unwrap();
    }
    let slot = save(&vm);
    assert_eq!(slot.history.len(), 32);
    let mut loaded = Vm::new(Arc::clone(vm.story()), PersistentStore::default());
    loaded.load(&slot).unwrap();
    assert_eq!(loaded.view().rollback, 32);
    loaded.rollback(32).unwrap();
    assert_eq!(text(&loaded), "Line 13.");
}

#[test]
fn loading_starts_the_music() {
    let (mut vm, _) = started("@bgm theme\nOne.\n\nTwo.\n");
    vm.step_advance().unwrap();
    let slot = save(&vm);
    let mut loaded = Vm::new(Arc::clone(vm.story()), PersistentStore::default());
    let outcome = loaded.load(&slot).unwrap();
    let plays = |command: &AudioCommand| matches!(command, AudioCommand::PlayBgm { key, .. } if key == "theme");
    assert!(outcome.transition.frames[0].audio.iter().any(plays));
}

#[test]
fn saves_survive_edits_of_the_script() {
    let scene = "## start\nOne.\n\nTwo.\n\nThree.\n\n@ending done\n";
    let (mut vm, _) = started(scene);
    vm.step_advance().unwrap();
    let mut slot = save(&vm);
    slot.beat.vars = serde_json::from_str(r#"{"love":4,"gone":1,"met":"text"}"#).unwrap();
    let load = |scene: &str| {
        let mut vm = Vm::new(story(scene), PersistentStore::default());
        let level = vm.load(&slot).unwrap().level;
        (text(&vm), level, vm)
    };
    let (line, level, vm) = load(&scene.replace("One.", "Zero.\n\nHalf.\n\nMore.\n\nOne."));
    assert_eq!((line.as_str(), level), ("Two.", MatchLevel::Fingerprint));
    // Variables keep what still fits.
    assert_eq!(vm.vars().get("love"), Some(&int(4)));
    assert_eq!(vm.vars().get("met"), Some(&Value::Bool(false)));
    assert_eq!(vm.vars().get("gone"), None);

    let (line, level, _) = load(&scene.replace("Two.", "Too."));
    assert_eq!((line.as_str(), level), ("Too.", MatchLevel::Ordinal));

    let (line, level, vm) = load("## start\n@set love += 1\nOnly.\n\n@ending done\n");
    assert_eq!((line.as_str(), level), ("Only.", MatchLevel::LabelStart));
    assert_eq!(vm.vars().get("love"), Some(&int(5)));
}

#[test]
fn saves_of_other_games_are_refused() {
    let (mut vm, _) = started("One.\n\nTwo.\n");
    let slot = save(&vm);
    let refused =
        |vm: &mut Vm, slot: &SaveSlot| matches!(vm.load(slot), Err(VmError::IncompatibleSave(_)));
    let mut other = slot.clone();
    other.format = 99;
    assert!(refused(&mut vm, &other));
    let other = source("One.\n").with(
        "kuroko.json",
        MANIFEST.replace("com.example.test", "com.example.other"),
    );
    assert!(refused(
        &mut Vm::new(story_of(&other), PersistentStore::default()),
        &slot
    ));
    let mut renamed = Vm::new(story("## begin\nHi.\n"), PersistentStore::default());
    assert!(renamed.load(&slot).is_err());
    assert_eq!(renamed.view().beat, Beat::Ready);
}

#[test]
fn only_a_running_story_can_be_saved() {
    let mut vm = vm("One.\n\n@wait 1s\n@ending done\n");
    assert!(vm.save(SaveInfo::default()).is_err());
    vm.start().unwrap();
    let line = save(&vm);
    vm.step_advance().unwrap();
    // A pause saves the line before it.
    assert_eq!(save(&vm), line);
    vm.step_advance().unwrap();
    assert!(vm.save(SaveInfo::default()).is_err());
}

#[test]
fn an_edited_story_goes_on_where_it_was() {
    let scene = "@bgm theme\nOne.\n\nTwo.\n\nThree.\n";
    let mut vm = vm(scene);
    assert_eq!(vm.reload(story(scene)).unwrap(), None);
    vm.start().unwrap();
    vm.step_advance().unwrap();
    let outcome = vm
        .reload(story("@bgm theme\nOne.\n\nNew.\n\nTwo.\n\nThree.\n"))
        .unwrap()
        .unwrap();
    assert_eq!(text(&vm), "Two.");
    let restarted = outcome.transition.frames[0]
        .audio
        .iter()
        .any(|c| matches!(c, AudioCommand::PlayBgm { .. }));
    assert!(!restarted, "the music goes on");
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "New.");
}

#[test]
fn what_changes_before_the_beat_shows_at_it() {
    let scene = |place: &str, gift: i64| {
        format!(
            "@show rin at={place}\nOne.\n\n@choice\n- Give -> @set love += {gift}\n- Keep -> @set met = true\n\nTwo.\n"
        )
    };
    let mut vm = vm(&scene("left", 1));
    vm.start().unwrap();
    vm.step_advance().unwrap();
    vm.choose(0).unwrap();
    assert_eq!(text(&vm), "Two.");
    let outcome = vm.reload(story(&scene("(0.9, 1)", 5))).unwrap().unwrap();
    assert!(outcome.exact);
    assert_eq!(text(&vm), "Two.");
    assert_eq!(vm.snapshot().characters[0].x, 0.9);
    assert_eq!(vm.vars().get("love"), Some(&int(5)));
    assert_eq!(vm.vars().get("met"), Some(&Value::Bool(false)));
    assert_eq!(vm.decisions(), [Decision::Choice(0)]);
}

#[test]
fn a_story_that_leads_elsewhere_now_keeps_its_state() {
    let before = "@set love = 3\nOne.\n\n@choice\n- On -> @jump #on\n- Off -> @jump #off\n\n## on\nHere.\n\n## off\nThere.\n";
    let after = before.replace("- On -> @jump #on", "- On -> @jump #off");
    let mut vm = vm(before);
    vm.start().unwrap();
    vm.step_advance().unwrap();
    vm.choose(0).unwrap();
    let outcome = vm.reload(story(&after)).unwrap().unwrap();
    assert!(!outcome.exact);
    assert_eq!(text(&vm), "Here.");
    assert_eq!(vm.vars().get("love"), Some(&int(3)));
}

#[test]
fn a_loop_stays_in_its_round() {
    let scene = "## start\n@set love += 1\nAgain.\n\n@if love < 5\n@jump #start\n@endif\nOut.\n";
    let mut vm = vm(scene);
    vm.start().unwrap();
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    assert_eq!(vm.vars().get("love"), Some(&int(3)));
    let outcome = vm
        .reload(story(&format!("{scene}\nMore.\n")))
        .unwrap()
        .unwrap();
    assert!(outcome.exact);
    assert_eq!(vm.vars().get("love"), Some(&int(3)));
}
