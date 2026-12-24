//! Variables that whoever tests the game sets.

use kuroko_script::Value;
use kuroko_vm::{PersistentStore, SaveInfo, Vm, VmError};

use crate::{int, started, story, text};

const SCENE: &str = "\
## start
First, {{love}}.

@set love += 1
Second, {{love}}.

@if love > 4
Dear.
@else
Hello.
@endif

@ending end
";

#[test]
fn a_value_set_by_hand_drives_what_comes() {
    let (mut vm, _) = started(SCENE);
    vm.step_advance().unwrap();
    assert!(!vm.is_by_hand());
    let shown = vm.set_variable("love", int(5)).unwrap();
    assert!(shown.instant && vm.is_by_hand());
    assert_eq!(text(&vm), "Second, 5.");
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "Dear.");

    // Loading and going back within what it changed keep it.
    let slot = vm.save(SaveInfo::default()).unwrap();
    let mut other = Vm::new(story(SCENE), PersistentStore::default());
    other.load(&slot).unwrap();
    assert!(other.is_by_hand());
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "Second, 5.");
    // Before that there is what was there before.
    vm.rollback(1).unwrap();
    assert_eq!((text(&vm).as_str(), vm.is_by_hand()), ("First, 0.", false));
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "Second, 1.");
}

#[test]
fn an_edit_of_the_script_leaves_it() {
    let (mut vm, _) = started(SCENE);
    vm.step_advance().unwrap();
    vm.set_variable("love", int(5)).unwrap();
    vm.step_advance().unwrap();
    // No playthrough of its own leads here.
    let edited = SCENE.replace("Dear.", "My dear, {{love}}.");
    let outcome = vm.reload(story(&edited)).unwrap().unwrap();
    assert_eq!((text(&vm).as_str(), outcome.exact), ("My dear, 5.", false));

    vm.rollback(1).unwrap();
    let edited = edited.replace("@set love += 1", "@bg roof\n@set love += 2");
    let outcome = vm.reload(story(&edited)).unwrap().unwrap();
    assert!(outcome.exact && vm.is_by_hand());
    assert_eq!(text(&vm), "Second, 5.");
    let backdrop = vm.snapshot().backdrop.expect("the new one is there");
    assert_eq!(backdrop.key, "roof");
    vm.rollback(1).unwrap();
    assert_eq!(vm.vars().get("love"), Some(&int(0)));

    // Going somewhere is going there the way the story does.
    vm.step_advance().unwrap();
    vm.set_variable("love", int(5)).unwrap();
    let anchor = vm.anchor().unwrap();
    vm.jump_to_anchor(&anchor).unwrap();
    assert_eq!((text(&vm).as_str(), vm.is_by_hand()), ("Second, 2.", false));
}

#[test]
fn only_what_a_variable_can_be_is_taken() {
    let (mut vm, _) = started(SCENE);
    let unknown = vm.set_variable("hate", int(1));
    assert_eq!(unknown, Err(VmError::UnknownVariable("hate".to_owned())));
    let wrong = vm.set_variable("love", Value::String("much".to_owned()));
    assert!(matches!(wrong, Err(VmError::WrongValue { .. })));
    assert!(!vm.is_by_hand());
    vm.set_variable("love", Value::Float(3.0)).unwrap();
    assert_eq!(vm.vars().get("love"), Some(&int(3)));
    vm.set_variable("persistent.runs", int(7)).unwrap();
    assert_eq!(vm.persistent().vars["runs"], int(7));
}
