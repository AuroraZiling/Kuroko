use kuroko_project::CallKind;
use kuroko_script::{Value, ValueType};
use kuroko_vm::{Beat, CallView, Decision, SaveInfo, Vm, VmError};
use serde_json::json;

use crate::{int, started, text};

const SCENE: &str = "Hi.\n\n@call ui:NameInput(default=name + \"!\") -> name\n**Rin**: {{name}}.\n\n@call logic:roll(dc=3) -> met\nRolled {{met}}.\n\n@call logic:log()\nDone.\n";

fn call(vm: &Vm) -> CallView {
    match &vm.view().beat {
        Beat::Call(call) => call.clone(),
        beat => panic!("expected a call, found {beat:?}"),
    }
}

#[test]
fn a_call_suspends_until_it_returns() {
    let (mut vm, _) = started(SCENE);
    vm.step_advance().unwrap();
    let view = call(&vm);
    assert_eq!(
        (view.target.as_str(), view.kind, view.module.as_str()),
        ("ui:NameInput", CallKind::Ui, "ui/NameInput.tsx")
    );
    assert_eq!(view.args["default"], Value::String("Yuma!".to_owned()));
    assert!(matches!(vm.step_advance(), Err(VmError::WrongState { .. })));

    let wrong = VmError::InvalidReturn {
        target: "ui:NameInput".to_owned(),
        expected: ValueType::String,
        found: "5".to_owned(),
    };
    assert_eq!(vm.resume_call(view.id, &json!(5)), Err(wrong));
    assert_eq!(call(&vm), view, "a wrong result leaves the call waiting");

    vm.resume_call(view.id, &json!("Kai")).unwrap();
    assert_eq!(text(&vm), "Kai.");
    assert_eq!(
        vm.decisions(),
        [Decision::Call(Some(Value::String("Kai".to_owned())))]
    );
    assert_eq!(
        vm.resume_call(view.id, &json!("Kai")),
        Err(VmError::StaleCall(view.id))
    );

    vm.step_advance().unwrap();
    let roll = call(&vm);
    assert_ne!(roll.id, view.id);
    assert_eq!(roll.args["dc"], int(3));
    assert_eq!(
        vm.resume_call(view.id, &json!(true)),
        Err(VmError::StaleCall(view.id))
    );
    vm.resume_call(roll.id, &json!(true)).unwrap();
    assert_eq!(text(&vm), "Rolled true.");

    // A call without a declared result ignores what it gets.
    vm.step_advance().unwrap();
    vm.resume_call(call(&vm).id, &json!({ "any": [1] }))
        .unwrap();
    assert_eq!(text(&vm), "Done.");
}

#[test]
fn a_call_can_be_taken_back_and_saved() {
    let (mut vm, _) = started(SCENE);
    vm.step_advance().unwrap();
    let suspended = vm.save(SaveInfo::default()).unwrap();
    let view = call(&vm);
    vm.resume_call(view.id, &json!("Kai")).unwrap();
    vm.rollback(1).unwrap();
    assert_eq!(call(&vm), view);
    assert_eq!(
        vm.vars().get("name"),
        Some(&Value::String("Yuma".to_owned()))
    );
    vm.resume_call(view.id, &json!("Ren")).unwrap();
    assert_eq!(text(&vm), "Ren.");

    vm.load(&suspended).unwrap();
    assert_eq!(call(&vm), view);
    vm.resume_call(view.id, &json!("Sol")).unwrap();
    assert_eq!(text(&vm), "Sol.");
}

#[test]
fn whole_floats_of_javascript_are_ints() {
    let scene = "@call logic:roll(dc=1) -> met\n@if met\nYes.\n@endif\n";
    let (mut vm, _) = started(scene);
    let id = call(&vm).id;
    assert!(vm.resume_call(id, &json!(1.0)).is_err());
    vm.resume_call(id, &json!(true)).unwrap();
    assert_eq!(text(&vm), "Yes.");
}

#[test]
fn going_back_passes_over_functions() {
    let (mut vm, _) = started(SCENE);
    vm.step_advance().unwrap();
    vm.resume_call(call(&vm).id, &json!("Kai")).unwrap();
    vm.step_advance().unwrap();
    assert_eq!(call(&vm).kind, CallKind::Logic);
    let suspended = vm.save(SaveInfo::default()).unwrap();
    vm.resume_call(call(&vm).id, &json!(true)).unwrap();
    assert_eq!(text(&vm), "Rolled true.");
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "Kai.", "a function would only run again");
    vm.load(&suspended).unwrap();
    assert_eq!(text(&vm), "Kai.");
}
