//! Going from menu to menu, and what a player chose before.

use std::{collections::BTreeSet, sync::Arc};

use kuroko_project::freeze_ids;
use kuroko_script::Shorthands;
use kuroko_vm::{
    AudioCommand, BACKLOG_LIMIT, Beat, Decision, PersistentStore, SaveInfo, Vm, VmError,
};

use crate::{RICH, days, go_on, int, source, started, story, story_of, text};

const FORK: &str = "@bg roof\nBefore.\n\n@choice\n- A -> @set love += 5; @jump #a\n- B -> @set love += 1\n\n@show rin\nOne.\n\n@jump #b\n\n## a\n@show sora\n@bg night\nOne.\n\n@jump #b\n\n## b\nTwo.\n\nThree.\n\n@ending done\n";

fn chosen(vm: &Vm) -> Vec<bool> {
    match &vm.view().beat {
        Beat::Choice(choice) => choice.options.iter().map(|option| option.chosen).collect(),
        beat => panic!("expected a menu, found {beat:?}"),
    }
}

#[test]
fn choosing_again_is_as_choosing_so_at_first() {
    let (mut again, _) = started(FORK);
    again.step_advance().unwrap();
    again.choose(0).unwrap();
    again.step_advance().unwrap();
    again.step_advance().unwrap();
    let transition = again.rollback_to_choice().unwrap();
    assert!(transition.instant && matches!(transition.view.beat, Beat::Choice(_)));
    assert_eq!(again.vars().get("love"), Some(&int(0)));
    again.choose(1).unwrap();

    let (mut first, _) = started(FORK);
    first.step_advance().unwrap();
    first.choose(1).unwrap();
    for _ in 0..3 {
        assert_eq!(again.vars(), first.vars());
        assert_eq!(again.snapshot(), first.snapshot());
        assert_eq!(again.decisions(), first.decisions());
        assert_eq!(again.view().beat, first.view().beat);
        assert_eq!(again.view().rollback, first.view().rollback);
        again.step_advance().unwrap();
        first.step_advance().unwrap();
    }
}

#[test]
fn going_back_leads_from_menu_to_menu() {
    let mut vm = Vm::new(days(3, "@ending done\n"), PersistentStore::default());
    vm.start().unwrap();
    assert_eq!(vm.rollback_to_choice(), Err(VmError::NoEarlierChoice));
    while vm.ending().is_none() {
        go_on(&mut vm, 0).unwrap();
    }
    // From the ending, which is not in the history, and then from each menu.
    for left in (0..3).rev() {
        vm.rollback_to_choice().unwrap();
        assert_eq!(vm.decisions(), vec![Decision::Choice(0); left]);
        assert!(matches!(vm.view().beat, Beat::Choice(_)));
    }
    assert_eq!(vm.rollback_to_choice(), Err(VmError::NoEarlierChoice));
}

#[test]
fn a_choice_beyond_the_history_is_known_by_its_save() {
    let lines: String = (0..BACKLOG_LIMIT + 20)
        .map(|n| format!("Line {n}.\n\n"))
        .collect();
    let scene = format!("Hi.\n\n@choice\n- A -> @set love = 1\n- B -> @set love = 2\n\n{lines}");
    let (mut vm, _) = started(&scene);
    let at_start = vm.save(SaveInfo::default()).unwrap();
    vm.step_advance().unwrap();
    let menu = vm.save(SaveInfo::default()).unwrap();
    assert!(!vm.is_last_choice(&menu), "nothing is chosen yet");
    vm.choose(0).unwrap();
    let after = vm.save(SaveInfo::default()).unwrap();
    for _ in 0..BACKLOG_LIMIT + 10 {
        vm.step_advance().unwrap();
    }
    assert_eq!(vm.rollback_to_choice(), Err(VmError::NoEarlierChoice));
    assert!(vm.is_last_choice(&menu));
    assert!(!vm.is_last_choice(&at_start) && !vm.is_last_choice(&after));
    // A menu on another way is another choice.
    let mut other = Vm::new(Arc::clone(vm.story()), PersistentStore::default());
    other.load(&menu).unwrap();
    assert!(!other.is_last_choice(&menu));
}

/// Plays `scene` to its end once, so that all of its first way is read.
fn read(scene: &str) -> Vm {
    let (mut vm, _) = started(scene);
    while vm.ending().is_none() {
        go_on(&mut vm, 0).unwrap();
    }
    vm
}

#[test]
fn going_forward_stops_at_what_wants_the_player() {
    let mut vm = read(RICH);
    vm.start().unwrap();
    let start = vm.snapshot();
    let transition = vm.skip_to_choice().unwrap();
    assert!(transition.instant && transition.frames.len() == 1);
    assert!(matches!(vm.view().beat, Beat::Call(_)), "a call");
    vm.resume_call(1, &serde_json::json!("X")).unwrap();
    let transition = vm.skip_to_choice().unwrap();
    assert!(matches!(transition.view.beat, Beat::Choice(_)), "a menu");
    assert!(vm.is_settled());
    vm.choose(0).unwrap();
    let transition = vm.skip_to_choice().unwrap();
    assert!(matches!(transition.view.beat, Beat::Choice(_)));
    assert_eq!(transition.frames[0].snapshot, vm.snapshot());
    // The music and ambience there, as after loading a save made there.
    let audio = &transition.frames[0].audio;
    assert!(!audio.iter().any(|command| {
        matches!(
            command,
            AudioCommand::PlaySe { .. } | AudioCommand::PlayVoice { .. }
        )
    }));
    assert!(audio.contains(&AudioCommand::StopBgm { fade_ms: 300 }));
    vm.choose(1).unwrap();
    assert!(matches!(vm.view().beat, Beat::Ended(_)), "an ending");
    // Every beat on the way can be gone back to.
    vm.rollback(usize::MAX).unwrap();
    assert_eq!(vm.snapshot(), start);
}

#[test]
fn going_forward_passes_no_new_line_unasked() {
    let (mut vm, _) = started(FORK);
    vm.step_advance().unwrap();
    vm.choose(0).unwrap();
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    vm.start().unwrap();
    vm.skip_to_choice().unwrap();
    vm.choose(0).unwrap();
    // The third line was seen and never left, so it is not read.
    let transition = vm.skip_to_choice().unwrap();
    assert_eq!(text(&vm), "Three.");
    assert!(!transition.view.seen);
    // From a line that is new it leads on, as skipping does.
    assert!(matches!(
        vm.skip_to_choice().unwrap().view.beat,
        Beat::Ended(_)
    ));

    let mut hasty = PersistentStore::default();
    hasty.preferences.skip_unread = true;
    let mut vm = Vm::new(story(FORK), hasty);
    vm.start().unwrap();
    vm.skip_to_choice().unwrap();
    vm.choose(0).unwrap();
    vm.skip_to_choice().unwrap();
    assert!(matches!(vm.view().beat, Beat::Ended(_)));
    assert!(matches!(
        vm.skip_to_choice(),
        Err(VmError::WrongState { .. })
    ));
}

#[test]
fn going_forward_in_a_circle_comes_to_an_end() {
    let (mut vm, _) = started("## start\nOne.\n\nTwo.\n\n@jump #start\n");
    vm.step_advance().unwrap();
    vm.step_advance().unwrap();
    let transition = vm.skip_to_choice().unwrap();
    assert!(matches!(transition.view.beat, Beat::Line(_)));
}

#[test]
fn chosen_options_stay_marked() {
    let (mut vm, _) = started(FORK);
    vm.step_advance().unwrap();
    assert_eq!(chosen(&vm), [false, false]);
    let slot = vm.save(SaveInfo::default()).unwrap();
    vm.choose(1).unwrap();
    vm.rollback_to_choice().unwrap();
    assert_eq!(chosen(&vm), [false, true], "after going back");
    vm.start().unwrap();
    vm.step_advance().unwrap();
    assert_eq!(chosen(&vm), [false, true], "in another playthrough");
    vm.load(&slot).unwrap();
    assert_eq!(chosen(&vm), [false, true], "after loading");
    // An option that could not be chosen is not marked.
    assert!(vm.choose(9).is_err());
    assert_eq!(vm.persistent().chosen.len(), 1);
}

#[test]
fn marks_stay_when_ids_are_frozen() {
    let (mut vm, _) = started(FORK);
    vm.step_advance().unwrap();
    vm.choose(0).unwrap();
    let profile = serde_json::to_string(vm.persistent()).unwrap();
    let frozen = freeze_ids("main", FORK, &BTreeSet::new(), &Shorthands::default());
    assert!(!frozen.added.is_empty());
    let (profile, whole) = PersistentStore::read(&profile);
    assert!(whole);
    let mut vm = Vm::new(story_of(&source(&frozen.source)), profile);
    assert!(vm.start().unwrap().view.seen);
    vm.step_advance().unwrap();
    assert!(vm.view().seen);
    assert_eq!(chosen(&vm), [true, false]);
    // What is marked from now on goes by the ids.
    vm.choose(1).unwrap();
    assert!(vm.persistent().chosen.contains("main_002/1"));
}

#[test]
fn a_jump_in_studio_shows_the_marks_and_makes_none() {
    let (mut vm, _) = started(FORK);
    vm.step_advance().unwrap();
    let menu = vm.anchor().unwrap();
    vm.choose(0).unwrap();
    let after = vm.anchor().unwrap();
    let profile = vm.persistent().clone();
    vm.jump_to_anchor(&after).unwrap();
    let outcome = vm.jump_to_anchor(&menu).unwrap();
    assert_eq!(&outcome.transition.view, vm.view());
    assert!(outcome.transition.view.seen);
    assert_eq!(chosen(&vm), [true, false]);
    assert_eq!(vm.persistent(), &profile);
}

#[test]
fn a_story_lists_its_music() {
    let source = source(
        "@bgm theme loop_start=1.5 loop_end=20\nOne.\n\n@bgm sad\n@bgm theme\n@bgm {{name}}\nTwo.\n",
    );
    let story = story_of(&source);
    let music: Vec<_> = story
        .music()
        .iter()
        .map(|piece| (piece.key.as_str(), piece.loop_start, piece.loop_end))
        .collect();
    assert_eq!(
        music,
        [("theme", Some(1.5), Some(20.0)), ("sad", None, None)]
    );
    assert_eq!(
        story.music()[0].path.as_deref(),
        Some("assets/audio/bgm/theme.ogg")
    );
}
