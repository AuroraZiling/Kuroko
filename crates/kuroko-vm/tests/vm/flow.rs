use kuroko_script::Value;
use kuroko_vm::{Beat, Decision, EndedView, PersistentStore, SaveInfo, Vm, VmError};

use crate::{go_on, int, source, started, story_of, text, vm};

#[test]
fn lines_advance_to_the_ending() {
    let (mut vm, _) = started("One.\n\n**Rin-chan** as \"???\": Two.\n\n@ending done \"Done\"\n");
    assert_eq!(text(&vm), "One.");
    let transition = vm.step_advance().unwrap();
    let Beat::Line(line) = &transition.view.beat else {
        panic!()
    };
    let speaker = line.speaker.as_ref().unwrap();
    assert_eq!(
        (speaker.id.as_deref(), speaker.name.as_str()),
        (Some("rin"), "???")
    );
    assert_eq!(speaker.color.as_deref(), Some("#f472b6"));
    vm.step_advance().unwrap();
    let ended = EndedView {
        ending: Some("done".to_owned()),
        title: Some("Done".to_owned()),
    };
    assert_eq!(vm.ending(), Some(&ended));
    assert!(vm.persistent().endings.contains("done"));
    assert!(matches!(vm.step_advance(), Err(VmError::WrongState { .. })));
}

#[test]
fn variables_conditions_and_interpolation() {
    let (vm, _) = started(
        "@set love = 3\n@set love *= 2\n@set love -= 1\n@set items += [\"a\", \"b\"]\n@set items -= \"a\"\n\
         @if love > 5\nNo.\n@elif love == 5 && contains(items, \"b\")\n{{name}} has {{items}} and {{love}}.\n@else\nNo.\n@endif\n",
    );
    assert_eq!(text(&vm), "Yuma has b and 5.");
}

#[test]
fn faulty_expressions_are_passed_over_with_a_notice() {
    let (vm, transition) = started(
        "@set love = 1 / love\n@set love += 9223372036854775807\n@set love += 1\n@if 1 % love == 0 || 1 / 0 == 1\nNo.\n@endif\nYes.\n",
    );
    assert_eq!(text(&vm), "Yes.");
    assert_eq!(vm.vars().get("love"), Some(&int(i64::MAX)));
    assert_eq!(transition.notices.len(), 3, "{:?}", transition.notices);
    assert!(transition.notices[0].ends_with("division by zero"));
    assert!(transition.notices[1].ends_with("the result is out of range"));
}

#[test]
fn menus_hide_and_disable_options() {
    let scene = "@set love = 1\nWell?\n\n@choice\n- A [if: love > 1] -> @jump #a\n- B [disabled_if: love < 2, hint: \"No {{love}}\"] -> @jump #a\n- C {{love}} -> @set met = true\n\nAfter.\n\n## a\n@return\n";
    let (mut vm, _) = started(scene);
    vm.step_advance().unwrap();
    let Beat::Choice(choice) = vm.view().beat.clone() else {
        panic!()
    };
    let options: Vec<_> = choice
        .options
        .iter()
        .map(|option| (option.index, option.runs[0].text.as_str(), option.enabled))
        .collect();
    assert_eq!(options, [(1, "B", false), (2, "C 1", true)]);
    assert_eq!(choice.prompt.unwrap().runs[0].text, "Well?");
    assert_eq!(vm.choose(0), Err(VmError::InvalidChoice(0)));
    assert_eq!(vm.choose(1), Err(VmError::InvalidChoice(1)));
    assert_eq!(vm.choose(9), Err(VmError::InvalidChoice(9)));
    vm.choose(2).unwrap();
    assert_eq!(text(&vm), "After.");
    assert_eq!(vm.vars().get("met"), Some(&Value::Bool(true)));
    assert_eq!(vm.decisions(), [Decision::Choice(2)]);
}

#[test]
fn a_menu_nobody_can_answer_is_passed() {
    let (vm, _) =
        started("@choice\n- A [if: met] -> @return\n- B [disabled_if: true] -> @return\n\nOn.\n");
    assert_eq!(text(&vm), "On.");
}

#[test]
fn labels_fall_through_and_scenes_connect() {
    let source = source("One.\n\n## two\nTwo.\n\n@jump next#start\n").with(
        "scenes/next.scene.md",
        "---\ndefault_mode: nvl\n---\nThree.\n\n@jump main#two\n",
    );
    let mut vm = Vm::new(story_of(&source), PersistentStore::default());
    vm.start().unwrap();
    let mut seen = vec![text(&vm)];
    for _ in 0..3 {
        vm.step_advance().unwrap();
        seen.push(format!("{} {:?}", text(&vm), vm.view().mode));
    }
    assert_eq!(seen, ["One.", "Two. Adv", "Three. Nvl", "Two. Adv"]);
}

#[test]
fn bubbles_and_messages_are_modes_of_their_own() {
    let (mut vm, _) = started(
        "@mode bubble\nOne.\n\n@mode chat as=Rin\n**Rin**: Two.\n\nThree.\n\n\
         @mode nvl\nFour.\n\n@mode chat\nFive.\n\nSix.\n",
    );
    let mut seen = Vec::new();
    let mut saves = Vec::new();
    loop {
        let view = vm.view();
        let own = view.own.as_deref().unwrap_or("-");
        seen.push(format!("{:?} {own} {}", view.mode, view.page.len()));
        saves.push(vm.save(SaveInfo::default()).unwrap());
        vm.step_advance().unwrap();
        if vm.ending().is_some() {
            break;
        }
    }
    assert_eq!(
        seen,
        [
            "Bubble - 0",
            "Chat rin 1",
            "Chat rin 2",
            "Nvl - 1",
            "Chat - 1",
            "Chat - 2"
        ]
    );
    // Going back, and loading, bring all of it back.
    for (at, save) in saves.iter().enumerate().rev() {
        vm.rollback(1).unwrap();
        let mut loaded = Vm::new(vm.story().clone(), PersistentStore::default());
        loaded.load(save).unwrap();
        for vm in [&vm, &loaded] {
            let view = vm.view();
            let own = view.own.as_deref().unwrap_or("-");
            assert_eq!(
                format!("{:?} {own} {}", view.mode, view.page.len()),
                seen[at]
            );
        }
    }
}

#[test]
fn the_end_of_a_scene_ends_the_story_quietly() {
    let (mut vm, _) = started("One.\n");
    vm.step_advance().unwrap();
    assert_eq!(
        vm.ending(),
        Some(&EndedView {
            ending: None,
            title: None
        })
    );
}

#[test]
fn an_endless_loop_is_an_error_that_changes_nothing() {
    let (mut vm, _) = started("One.\n\n@set love = 5\n\n## a\n@set met = !met\n@jump #a\n");
    let before = vm.clone();
    let Err(VmError::InfiniteLoop(at)) = vm.step_advance() else {
        panic!()
    };
    assert_eq!(at.file, "scenes/main.scene.md");
    assert!((6..=7).contains(&at.line));
    assert_eq!(vm.vars(), before.vars());
    assert_eq!(vm.view(), before.view());
}

#[test]
fn broken_references_do_not_stop_the_story() {
    let (mut vm, transition) = started(
        "@show nobody\n@move rin at=left\n@call ui:Gone()\n@bg nowhere\n@bgm nothing\n**Nobody**: Hi {{who}}.\n\n@jump #gone\n",
    );
    assert_eq!(text(&vm), "Hi {{who}}.");
    assert_eq!(transition.notices.len(), 3, "{:?}", transition.notices);
    let Beat::Line(line) = &transition.view.beat else {
        panic!()
    };
    assert_eq!(line.speaker.as_ref().unwrap().name, "Nobody");
    vm.step_advance().unwrap();
    assert_eq!(
        vm.ending(),
        Some(&EndedView {
            ending: None,
            title: None
        })
    );
}

#[test]
fn a_missing_entry_is_an_error() {
    assert_eq!(
        vm("## other\nHi.\n").start(),
        Err(VmError::NoEntry("main#start".to_owned()))
    );
}

#[test]
fn read_beats_are_remembered_across_playthroughs() {
    let mut vm = vm("One.\n\nTwo.\n\n@return\n");
    assert!(!vm.start().unwrap().view.seen);
    assert!(!vm.step_advance().unwrap().view.seen);
    vm.step_advance().unwrap();
    assert!(vm.start().unwrap().view.seen);
    assert!(vm.step_advance().unwrap().view.seen);
}

#[test]
fn the_hud_shows_expressions() {
    let (mut vm, _) = started("@set love = 2\nOne.\n\n@hud hide\nTwo.\n\n@hud show\nThree.\n");
    let hud = vm.view().hud.clone().unwrap();
    assert_eq!((hud[0].label.as_str(), &hud[0].value), ("Love", &int(20)));
    vm.step_advance().unwrap();
    assert_eq!(vm.view().hud, None);
    go_on(&mut vm, 0).unwrap();
    assert!(vm.view().hud.is_some());
}

#[test]
fn nvl_pages_fill_until_cleared() {
    let (mut vm, _) = started(
        "@mode nvl\nOne.\n\n**Rin**: Two.\n\n@mode nvl_clear\nThree.\n\n@mode adv\nFour.\n",
    );
    let page = |vm: &Vm| {
        vm.view()
            .page
            .iter()
            .map(|line| line.runs[0].text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(page(&vm), ["One."]);
    vm.step_advance().unwrap();
    assert_eq!(page(&vm), ["One.", "Two."]);
    vm.step_advance().unwrap();
    assert_eq!(page(&vm), ["Three."]);
    vm.step_advance().unwrap();
    assert!(page(&vm).is_empty());
}
