use kuroko_script::Value;
use kuroko_vm::{BACKLOG_LIMIT, Beat, VmError};

use crate::{int, started, text};

const SCENE: &str = "@bg roof\n@show rin\nBefore.\n\n@choice\n- A -> @set love += 5; @set persistent.cleared = true; @show sora; @bg night; @cg kiss\n- B -> @set love += 1\n\nAfter.\n\n@ending done\n";

#[test]
fn going_back_over_a_choice_reverts_the_story_and_keeps_the_profile() {
    let (mut vm, _) = started(
        SCENE
            .replace("; @show sora; @bg night; @cg kiss", "")
            .as_str(),
    );
    let first = (vm.snapshot(), vm.vars().clone());
    vm.step_advance().unwrap();
    let menu = (vm.view().clone(), vm.snapshot(), vm.vars().clone());
    vm.choose(0).unwrap();
    assert_eq!(vm.vars().get("love"), Some(&int(5)));
    let profile = vm.persistent().clone();
    assert_eq!(profile.vars["cleared"], Value::Bool(true));

    let transition = vm.rollback(1).unwrap();
    assert!(transition.instant);
    assert_eq!((vm.snapshot(), vm.vars().clone()), (menu.1, menu.2));
    assert_eq!(vm.view().beat, menu.0.beat);
    assert_eq!(vm.view().rollback, 1);
    assert_eq!(vm.decisions(), []);
    assert_eq!(vm.persistent(), &profile);

    vm.rollback(1).unwrap();
    assert_eq!((vm.snapshot(), vm.vars().clone()), first);
    assert_eq!(vm.rollback(1), Err(VmError::NothingToRollBack));

    // The other option works as if the first had never been taken.
    vm.step_advance().unwrap();
    vm.choose(1).unwrap();
    assert_eq!(vm.vars().get("love"), Some(&int(1)));
    assert_eq!(vm.persistent().vars, profile.vars);
}

#[test]
fn staging_reverts_too() {
    let (mut vm, _) = started(
        "@bg roof\n@show rin\nOne.\n\n@bg night\n@show sora\n@camera zoom=2\n@fx sepia\n@hud hide\nTwo.\n",
    );
    let first = vm.snapshot();
    vm.step_advance().unwrap();
    assert_ne!(vm.snapshot(), first);
    let transition = vm.rollback(1).unwrap();
    assert_eq!(vm.snapshot(), first);
    assert_eq!(transition.frames.len(), 1);
    assert_eq!(transition.frames[0].snapshot, first);
    assert!(transition.view.hud.is_some());
}

#[test]
fn several_steps_at_once_stop_at_the_beginning() {
    let (mut vm, _) = started("1\n\n2\n\n3\n\n4\n\n5\n");
    for _ in 0..4 {
        vm.step_advance().unwrap();
    }
    vm.rollback(2).unwrap();
    assert_eq!(text(&vm), "3");
    vm.rollback(99).unwrap();
    assert_eq!(text(&vm), "1");
}

#[test]
fn pauses_are_passed_on_the_way_back() {
    let (mut vm, _) = started("One.\n\n@wait 1s\nTwo.\n\n@ending done\n");
    vm.step_advance().unwrap();
    assert!(matches!(vm.view().beat, Beat::Wait(_)));
    // From the pause itself, one step leads to the line before it.
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "One.");
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "One.");
}

#[test]
fn an_ending_can_be_taken_back() {
    let (mut vm, _) = started("One.\n\n@ending done\n");
    vm.step_advance().unwrap();
    assert_eq!(vm.view().rollback, 1);
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "One.");
    assert!(vm.persistent().endings.contains("done"));
}

#[test]
fn the_history_is_bounded() {
    let scene: String = (0..300).map(|i| format!("Line {i}.\n\n")).collect();
    let (mut vm, _) = started(&scene);
    for _ in 0..299 {
        vm.step_advance().unwrap();
    }
    assert_eq!(vm.view().rollback, BACKLOG_LIMIT);
    vm.rollback(usize::MAX).unwrap();
    assert_eq!(text(&vm), "Line 99.");
}

#[test]
fn the_backlog_leads_back() {
    let (mut vm, _) = started(
        "One.\n\n@voice v1 char=rin\n**Rin**: Two {{love}}.\n\n@set love = 1\n@wait 1s\nThree.\n",
    );
    for _ in 0..3 {
        vm.step_advance().unwrap();
    }
    let backlog = vm.backlog();
    let lines: Vec<_> = backlog
        .iter()
        .map(|entry| (entry.steps, entry.runs[0].text.as_str()))
        .collect();
    assert_eq!(lines, [(2, "One."), (1, "Two 0."), (0, "Three.")]);
    assert_eq!(backlog[1].voice.as_ref().unwrap().key, "v1");
    vm.rollback(backlog[1].steps).unwrap();
    assert_eq!(text(&vm), "Two 0.");
}
