use kuroko_runtime::{RemoteCommand, RemoteEvent};
use kuroko_vm::Beat;
use serde_json::json;

use crate::{bundle, player};

fn command(value: serde_json::Value) -> RemoteCommand {
    serde_json::from_value(value).unwrap()
}

#[test]
fn studio_jumps_to_a_beat_and_hears_where_it_is() {
    let mut player = player();
    player.remote(command(json!({ "op": "start" }))).unwrap();
    player.remote(command(json!({ "op": "advance" }))).unwrap();
    let RemoteEvent::Beat { anchor, exact, .. } = player.report();
    let anchor = anchor.unwrap();
    assert!(exact);

    let mut fresh = crate::player();
    let jump = json!({ "op": "jump", "anchor": anchor });
    let step = fresh.remote(command(jump)).unwrap().unwrap();
    let Beat::Line(line) = step.view.beat else {
        panic!("the anchor is a line's");
    };
    assert_eq!(line.runs[0].text, "Sugar?");
    assert!(step.instant);
}

#[test]
fn an_edited_project_keeps_the_place() {
    let mut player = player();
    let mut edited = bundle();
    let scene = edited.files.get_mut("scenes/ch01.scene.md").unwrap();
    *scene = scene.replace("Sugar?", "Milk?");
    let reload = RemoteCommand::Reload { bundle: edited };
    assert_eq!(player.remote(reload.clone()).unwrap(), None);

    player.start().unwrap();
    player.advance().unwrap();
    let step = player.remote(reload).unwrap().unwrap();
    let Beat::Line(line) = step.view.beat else {
        panic!("still at the line");
    };
    assert_eq!(line.runs[0].text, "Milk?");
}

#[test]
fn a_broken_project_changes_nothing() {
    let mut player = player();
    player.start().unwrap();
    let mut broken = bundle();
    broken.files.insert("kuroko.json".into(), "{".into());
    let reload = RemoteCommand::Reload { bundle: broken };
    assert!(player.remote(reload).is_err());
    assert!(player.advance().is_ok());
}
