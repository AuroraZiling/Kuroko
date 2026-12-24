//! Pictures of a story, as `kuroko render` takes them.

use std::sync::Arc;

use kuroko_project::{MemorySource, Project};
use kuroko_stage_gpu::{OffscreenError, StageExtras};
use kuroko_vm::{PersistentStore, Story, Vm};

use crate::{BLUE, Set, assert_color, at, camera};

const MANIFEST: &str = r#"{ "schema_version": 1, "id": "com.example.test", "title": "Test",
  "version": "0.1.0", "entry_scene": "main" }"#;
const RIN: &str = "id: rin\nname: Rin\ntheme_color: \"#f472b6\"\nexpressions:\n  normal:\n    placeholder: \"Leaning on the fence\"\n";

#[test]
fn a_storyboard_stands_in_for_missing_art() {
    let source = MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("characters/rin.yaml", RIN)
        .with(
            "scenes/main.scene.md",
            "@bg roof \"The roof\" transition=none\n@show rin/normal\n**Rin** (normal): Hello.\n",
        );
    let project = Project::load(&source).expect("the project loads").project;
    let mut vm = Vm::new(Arc::new(Story::new(project)), PersistentStore::default());
    vm.start().expect("the story starts");
    vm.finish_beat();
    let still = camera().still(vm.snapshot(), "nowhere", StageExtras::default(), 960);
    let still = still.expect("a picture");
    assert_eq!(still.dimensions(), (960, 540));
    assert!(still.pixels().all(|pixel| pixel.0[3] == 255));
    // The pink line around her, and something under it.
    let [red, green, ..] = at(&still, 0.5, 0.9);
    let pink = still
        .pixels()
        .filter(|pixel| pixel.0[0] > 220 && pixel.0[1] < 140 && pixel.0[2] > 150);
    assert!(pink.count() > 200 && red > green);
}

#[test]
fn a_still_is_taken_in_the_shape_of_the_stage() {
    let set = Set::new();
    set.plain("bg.png", BLUE);
    let mut state = crate::state(Some("bg.png"), vec![], serde_json::json!([]));
    state["snapshot"]["width"] = 1280.into();
    state["snapshot"]["height"] = 960.into();
    let snapshot = serde_json::from_value(state["snapshot"].take()).expect("a snapshot");
    let still = camera().still(snapshot, set.root(), StageExtras::default(), 400);
    let still = still.expect("a picture");
    assert_eq!(still.dimensions(), (400, 300));
    assert_color(at(&still, 0.5, 0.5), BLUE, 1);
}

#[test]
fn a_picture_of_no_size_is_refused() {
    let state = crate::state(None, vec![], serde_json::json!([]));
    let snapshot = serde_json::from_value(state["snapshot"].clone()).expect("a snapshot");
    let refused = camera().still(snapshot, "nowhere", StageExtras::default(), 0);
    assert!(matches!(refused, Err(OffscreenError::Size(_))));
}
