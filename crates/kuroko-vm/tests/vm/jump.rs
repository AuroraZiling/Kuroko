use kuroko_project::{BeatAnchor, MatchLevel};
use kuroko_vm::{Beat, Decision, PersistentStore, Vm, VmError};
use serde_json::json;

use crate::{RICH, days, int, started, text, vm};

/// Plays `route` with mocked calls until the beat at `anchor`.
fn play_to(vm: &mut Vm, anchor: &BeatAnchor, decisions: &[Decision]) {
    let mut decisions = decisions.iter();
    vm.start().unwrap();
    while vm.anchor().as_ref() != Some(anchor) {
        match &vm.view().beat {
            Beat::Choice(_) => {
                let Some(Decision::Choice(index)) = decisions.next() else {
                    panic!("a choice")
                };
                vm.choose(*index).unwrap();
            }
            Beat::Call(call) => {
                let id = call.id;
                let Some(Decision::Call(value)) = decisions.next() else {
                    panic!("a call")
                };
                vm.resume_call(id, &json!(value)).unwrap();
            }
            _ => drop(vm.step_advance().unwrap()),
        }
    }
}

#[test]
fn a_jump_gives_what_playing_there_gives() {
    let vm = vm(RICH);
    let scene = vm.story().project().scene("main").unwrap().clone();
    let mut jumps = 0;
    for label in scene.beats() {
        for ordinal in 0..label.beats.len() {
            let anchor = scene.anchor(&label.label, ordinal).unwrap();
            let mut jumped = vm.clone();
            let outcome = jumped.jump_to_anchor(&anchor).unwrap();
            // The mocked roll fails, so nobody hears "Lucky."
            assert_eq!(
                outcome.exact,
                label.beats[ordinal].text != "Lucky.",
                "{}",
                label.beats[ordinal].text
            );
            assert!(outcome.transition.instant);
            if !outcome.exact {
                continue;
            }
            let mut played = vm.clone();
            play_to(&mut played, &anchor, jumped.decisions());
            assert_eq!(jumped.anchor(), played.anchor());
            assert_eq!(
                serde_json::to_string(&jumped.snapshot()).unwrap(),
                serde_json::to_string(&played.snapshot()).unwrap()
            );
            assert_eq!(
                (jumped.vars(), jumped.stage()),
                (played.vars(), played.stage())
            );
            assert_eq!(jumped.view().page, played.view().page);
            assert_eq!(jumped.view().hud, played.view().hud);
            assert_eq!(jumped.view().rollback, played.view().rollback);
            jumps += 1;
        }
    }
    assert_eq!(jumps, 13);
}

#[test]
fn looking_around_unlocks_nothing() {
    let mut vm = vm(RICH);
    let before = vm.persistent().clone();
    let anchor = vm
        .story()
        .project()
        .scene("main")
        .unwrap()
        .anchor("stay", 3)
        .unwrap();
    vm.jump_to_anchor(&anchor).unwrap();
    assert_eq!(text(&vm), "Fin.");
    assert_eq!(vm.persistent(), &before);
}

#[test]
fn unreachable_beats_are_shown_too() {
    let scene = "## start\n@set love = 1\n@bg roof\nOne.\n\n@if love > 5\n@show rin\n@set love += 1\nHidden.\n@endif\n@ending done\n\n## lost\n@show sora\nLost.\n\n@return\n";
    let (mut vm, _) = started(scene);
    let anchor = |label: &str, ordinal| {
        vm.story()
            .project()
            .scene("main")
            .unwrap()
            .anchor(label, ordinal)
            .unwrap()
    };
    let (hidden, lost) = (anchor("start", 1), anchor("lost", 0));
    let outcome = vm.jump_to_anchor(&hidden).unwrap();
    assert!(!outcome.exact);
    assert_eq!(text(&vm), "Hidden.");
    assert_eq!(vm.vars().get("love"), Some(&int(2)));
    assert_eq!(vm.snapshot().characters[0].id, "rin");
    assert_eq!(vm.view().rollback, 1);

    assert!(!vm.jump_to_anchor(&lost).unwrap().exact);
    assert_eq!(text(&vm), "Lost.");
    assert_eq!(vm.snapshot().characters[0].id, "sora");
}

#[test]
fn anchors_are_matched_like_saves() {
    let (mut vm, _) = started("## start\nOne.\n\nTwo.\n");
    let mut anchor = vm.anchor().unwrap();
    anchor.text_hash = "0".to_owned();
    anchor.ordinal = 1;
    assert_eq!(
        vm.jump_to_anchor(&anchor).unwrap().level,
        MatchLevel::Ordinal
    );
    assert_eq!(text(&vm), "Two.");
    anchor.ordinal = 9;
    assert_eq!(
        vm.jump_to_anchor(&anchor).unwrap().level,
        MatchLevel::LabelStart
    );
    assert_eq!(text(&vm), "One.");
    anchor.label = "gone".to_owned();
    assert_eq!(
        vm.jump_to_anchor(&anchor),
        Err(VmError::UnknownAnchor("main#gone".to_owned()))
    );
}

#[test]
fn the_shortest_way_is_found_past_loops() {
    let scene = "## hub\n@choice\n- Wait -> @set love += 1; @jump #hub\n- Go [if: love >= 3] -> @jump #end\n\n## end\nDone.\n";
    let mut vm = vm(&scene.replace("hub", "start"));
    let anchor = vm
        .story()
        .project()
        .scene("main")
        .unwrap()
        .anchor("end", 0)
        .unwrap();
    assert!(vm.jump_to_anchor(&anchor).unwrap().exact);
    let choices = [0, 0, 0, 1].map(Decision::Choice);
    assert_eq!(vm.decisions(), choices);
}

#[test]
fn a_beat_behind_many_choices_is_reached_as_a_player_would() {
    // Whether or not the choices still matter there.
    let every = (0..40).map(|day| format!("@if day{day}\nYes.\n@endif\n"));
    for end in [
        "Here.\n",
        &format!("Here.\n\n{}", every.collect::<String>()),
    ] {
        let mut vm = Vm::new(days(40, end), PersistentStore::default());
        let scene = vm.story().project().scene("main").unwrap();
        let anchor = scene.anchor("d39", 0).unwrap();
        let outcome = vm.jump_to_anchor(&anchor).unwrap();
        assert!(outcome.exact);
        assert_eq!(text(&vm), "Here.");
        assert_eq!(vm.decisions().len(), 40);
    }
}
