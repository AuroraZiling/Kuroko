use kuroko_script::Value;
use kuroko_vm::{BACKLOG_LIMIT, Beat, SaveInfo, Vm, VmError};

use crate::{int, started, text, vm};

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
    // The same menu, but for the mark on the option taken.
    let mut marked = menu.0.beat;
    let Beat::Choice(choice) = &mut marked else {
        panic!("expected a menu")
    };
    choice.options[0].chosen = true;
    assert_eq!(vm.view().beat, marked);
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

fn runs(vm: &Vm) -> &Value {
    &vm.persistent().vars["runs"]
}

#[test]
fn going_back_counts_nothing_twice() {
    for count in [
        "@set persistent.runs += 1",
        "@set persistent.runs = persistent.runs + 1",
        "@set persistent.runs = min(1 + persistent.runs, 99)",
    ] {
        let (mut vm, _) = started(&format!(
            "One.\n\n{count}\nTwo.\n\nThree.\n\n@ending done\n"
        ));
        for _ in 0..3 {
            vm.step_advance().unwrap();
            vm.step_advance().unwrap();
            vm.rollback(2).unwrap();
            assert_eq!(text(&vm), "One.");
            assert_eq!(runs(&vm), &int(1), "{count}");
        }
        // Another playthrough is another count.
        vm.start().unwrap();
        vm.step_advance().unwrap();
        assert_eq!(runs(&vm), &int(2), "{count}");
    }
}

#[test]
fn a_loop_counts_every_round_once() {
    let (mut vm, _) = started("## start\nAgain.\n\n@set persistent.runs += 1\n@jump #start\n");
    for _ in 0..3 {
        vm.step_advance().unwrap();
    }
    assert_eq!(runs(&vm), &int(3));
    vm.rollback(2).unwrap();
    for _ in 0..3 {
        vm.step_advance().unwrap();
    }
    assert_eq!(runs(&vm), &int(4), "two rounds again and a new one");
}

#[test]
fn what_is_set_from_the_story_follows_the_story() {
    let scene = "Hi.\n\n@choice\n- A -> @set love = 3\n- B -> @set love = 7\n\n@set persistent.runs = max(persistent.runs, love)\nBye.\n";
    let (mut vm, _) = started(scene);
    vm.step_advance().unwrap();
    vm.choose(0).unwrap();
    assert_eq!(runs(&vm), &int(3));
    vm.rollback(1).unwrap();
    vm.choose(1).unwrap();
    assert_eq!(runs(&vm), &int(7));
}

#[test]
fn a_save_remembers_what_it_has_counted() {
    let scene = "One.\n\n@set persistent.runs += 1\nTwo.\n\nThree.\n";
    let (mut first, _) = started(scene);
    first.step_advance().unwrap();
    let slot = first.save(SaveInfo::default()).unwrap();
    let slot = serde_json::from_str(&serde_json::to_string(&slot).unwrap()).unwrap();
    let mut vm = Vm::new(vm(scene).story().clone(), first.persistent().clone());
    vm.load(&slot).unwrap();
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "One.");
    vm.step_advance().unwrap();
    assert_eq!(runs(&vm), &int(1));
    // The same after an edit in Studio.
    vm.rollback(1).unwrap();
    let edited = crate::story(&scene.replace("Three.", "Four."));
    vm.reload(edited).unwrap();
    vm.step_advance().unwrap();
    assert_eq!((text(&vm), runs(&vm)), ("Two.".into(), &int(1)));
}
