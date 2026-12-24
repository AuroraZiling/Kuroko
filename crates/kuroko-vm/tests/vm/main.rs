//! Tests of the VM, over in-memory projects.
#![allow(missing_docs)]

mod audio;
mod by_hand;
mod calls;
mod choices;
mod determinism;
mod flow;
mod jump;
mod languages;
mod map;
mod playtest;
mod presentation;
mod replays;
mod rollback;
mod saves;
mod staging;
mod stories;

use std::sync::Arc;

use kuroko_project::{MemorySource, Project};
use kuroko_script::Value;
use kuroko_vm::{Beat, PersistentStore, Story, Transition, Vm, VmError};

const MANIFEST: &str = r#"{
  "schema_version": 1, "id": "com.example.test", "title": "Test", "version": "0.1.0",
  "entry_scene": "main",
  "variables": {
    "name": { "type": "string", "default": "Yuma" },
    "love": { "type": "int", "default": 0 },
    "met": { "type": "bool", "default": false },
    "items": { "type": "list", "default": [] }
  },
  "persistent_variables": {
    "cleared": { "type": "bool", "default": false },
    "runs": { "type": "int", "default": 0 }
  }
}"#;

const RIN: &str = "id: rin\nname: Rin\naliases: [\"Rin-chan\"]\ntheme_color: \"#f472b6\"\nvoice_gain: 0.8\ndefault_scale: 1.5\nexpressions:\n  normal: \"assets/chars/rin_normal.png\"\n  shy:\n    placeholder: \"Blushing\"\n";
const SORA: &str = "id: sora\nname: Sora\nexpressions:\n  calm: \"assets/chars/sora_calm.png\"\n";

const EXTENSIONS: &str = r#"{ "calls": {
    "ui:NameInput": { "kind": "ui", "module": "./NameInput.tsx",
      "args_schema": { "default": { "type": "string", "optional": true } },
      "returns_schema": { "type": "string" }, "mock_return": "Mock" },
    "logic:roll": { "kind": "logic", "module": "./logic.ts", "args_schema": { "dc": { "type": "int" } },
      "returns_schema": { "type": "bool" }, "mock_return": false },
    "logic:duel": { "kind": "logic", "module": "./logic.ts", "returns_schema": { "type": "string" },
      "mock_return": "lost", "other_mock_returns": ["won", "fled"] },
    "logic:count": { "kind": "logic", "module": "./logic.ts",
      "returns_schema": { "type": "int" }, "mock_return": 0 },
    "logic:log": { "kind": "logic", "module": "./logic.ts" }
} }"#;

const THEME: &str =
    r#"{ "hud": { "enabled": true, "items": [{ "label": "Love", "expr": "love * 10" }] } }"#;

/// A project whose entry scene is `scene`.
pub(crate) fn source(scene: &str) -> MemorySource {
    MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("theme.json", THEME)
        .with("characters/rin.yaml", RIN)
        .with("characters/sora.yaml", SORA)
        .with("ui/extensions.json", EXTENSIONS)
        .with("scenes/main.scene.md", scene)
        .with_asset("assets/chars/rin_normal.png")
        .with_asset("assets/chars/sora_calm.png")
        .with_asset("assets/bg/roof.png")
        .with_asset("assets/masks/clock.png")
        .with_asset("assets/audio/bgm/theme.ogg")
        .with_asset("assets/audio/bgm/sad.ogg")
}

pub(crate) fn story_of(source: &MemorySource) -> Arc<Story> {
    Arc::new(Story::new(
        Project::load(source).expect("the project loads").project,
    ))
}

pub(crate) fn story(scene: &str) -> Arc<Story> {
    story_of(&source(scene))
}

/// A story of `days` with a yes or no at the end of each, kept as `day0`, `day1`
/// and so on. What it ends with is up to `end`.
pub(crate) fn days(days: usize, end: &str) -> Arc<Story> {
    let mut manifest: serde_json::Value = serde_json::from_str(MANIFEST).expect("it is JSON");
    let mut scene = "## start\n\nIt begins.\n\n".to_owned();
    for day in 0..days {
        manifest["variables"][format!("day{day}")] =
            serde_json::json!({ "type": "bool", "default": false });
        scene += &format!(
            "Day {day}.\n\n@choice\n- Yes -> @set day{day} = true; @set love += {day}\n- No -> @jump #d{day}\n\n## d{day}\n\n"
        );
    }
    scene += end;
    story_of(&source(&scene).with("kuroko.json", manifest.to_string()))
}

pub(crate) fn vm(scene: &str) -> Vm {
    Vm::new(story(scene), PersistentStore::default())
}

/// A VM at the first beat of `scene`, with the transition there.
pub(crate) fn started(scene: &str) -> (Vm, Transition) {
    let mut vm = vm(scene);
    let transition = vm.start().expect("the story starts");
    (vm, transition)
}

/// The text of the current line.
#[track_caller]
pub(crate) fn text(vm: &Vm) -> String {
    match &vm.view().beat {
        Beat::Line(line) => line.runs.iter().map(|run| run.text.as_str()).collect(),
        beat => panic!("expected a line, found {beat:?}"),
    }
}

/// Goes on by one beat: options in turn come from `choose`, calls return `"X"`.
pub(crate) fn go_on(vm: &mut Vm, choose: usize) -> Result<Transition, VmError> {
    match &vm.view().beat {
        Beat::Choice(choice) => {
            let enabled: Vec<_> = choice
                .options
                .iter()
                .filter(|option| option.enabled)
                .collect();
            let index = enabled[choose % enabled.len()].index;
            vm.choose(index)
        }
        Beat::Call(call) => {
            let result = match call.target.as_str() {
                "logic:roll" => serde_json::json!(choose.is_multiple_of(2)),
                _ => serde_json::json!("X"),
            };
            vm.resume_call(call.id, &result)
        }
        Beat::Ready => vm.start(),
        _ => vm.step_advance(),
    }
}

pub(crate) fn int(value: i64) -> Value {
    Value::Int(value)
}

/// A story that uses everything.
pub(crate) const RICH: &str = r#"---
title: The Rooftop
---
## start | Sunset
@bg roof "Evening" transition=fade_black(0.8s) wait
@bgm theme fade=1s
@bgs wind wind_loop
@show rin at=left enter=slide_left(0.4s)
@show sora
**Rin** (shy): You {shake}came{/shake}{w=0.5}, {{name}}.{do: @se bell; @show rin/normal at=right} Good.

@call ui:NameInput(default=name) -> name
@set love += 1
@set items += ["letter"]
@camera zoom=1.2 pan=(0.1,0) shake=0.5(0.3s)
Wind.

@choice
- Stay -> @set love += 2; @set persistent.runs += 1; @jump #stay
- Roll -> @call logic:roll(dc=love) -> met
- Leave [if: contains(items, "letter")] -> @jump #leave

@if met
**Sora**: Lucky.
@else
**Sora**: Unlucky.
@endif
@wait 0.5s
@fx rain intensity=0.4
@jump #leave

## stay | Staying
@mode nvl
@cg kiss "They kiss"
First.

Second.
@mode nvl_clear
Third.

@mode adv
@bg roof
@stop bgm fade=1s
**rin**: Fin.

@choice
- Again [disabled_if: love > 6, hint: "Too much"] -> @set love += 2; @jump #start
- End -> @set persistent.cleared = true

@ending good "Good"

## leave
@hide sora exit=fade(0.2s)
@hud hide
@bgm sad
Bye.

@ending bad "Bad"
"#;
