//! Calls that are declared in files of their own, and how values are asked for.

use kuroko_project::{AssetKind, Control, FieldType, MemorySource, Project, ProjectBundle, check};
use kuroko_script::Value;

use crate::{assert_only, findings, load, report, source};

const TUNER: &str = r##"{
  "id": "ui:Tuner",
  "kind": "ui",
  "name": "Tuner",
  "module": "./Tuner.tsx",
  "args_schema": {
    "night": { "type": "int", "editor": { "label": "Night", "options": [1, 2, { "value": 3, "label": "The third" }] } },
    "cover": { "type": "asset", "kind": "bg", "optional": true },
    "guest": { "type": "character", "optional": true },
    "back": { "type": "label", "optional": true },
    "gain": { "type": "float", "optional": true, "editor": { "control": "slider", "min": 0, "max": 1, "step": 0.1, "advanced": true } }
  },
  "returns_schema": { "type": "string" },
  "results": [{ "value": "numbers", "name": "The numbers" }, { "value": "music", "name": "Music" }]
}"##;

const SCENE: &str = "## start\n@call ui:Tuner(night=3) -> player.name\n@ending done \"Done\"\n";

/// Uses a directive of the project.
const BEAT: &str = "## start\n@beat strength=0.02\n@ending done \"Done\"\n";

/// A game whose `ui/Tuner/component.json` is `component`.
fn game(component: &str, scene: &str) -> MemorySource {
    source(scene)
        .with(
            "ui/extensions.json",
            r#"{ "components": ["./Tuner/component.json"] }"#,
        )
        .with("ui/Tuner/component.json", component)
        .with_asset("ui/Tuner/Tuner.tsx")
}

#[test]
fn a_component_is_a_call_like_any_other() {
    let game = game(TUNER, SCENE);
    assert_eq!(findings(&game), Vec::<String>::new());
    let project = load(&game).project;
    let call = &project.extensions.calls["ui:Tuner"];
    assert_eq!(call.module_path(), "ui/Tuner/Tuner.tsx");
    assert_eq!(call.component.as_deref(), Some("ui/Tuner/component.json"));
    let args: Vec<_> = call.args_schema.keys().map(String::as_str).collect();
    assert_eq!(args, ["night", "cover", "guest", "back", "gain"]);
    assert_eq!(call.args_schema["cover"].field_type, FieldType::Asset);
    let gain = call.args_schema["gain"].editor.as_ref().expect("a hint");
    assert_eq!((gain.control, gain.max), (Some(Control::Slider), Some(1.0)));
    // The first of the results is what a playtest takes, and it tries the rest.
    let text = |text: &str| Value::String(text.to_owned());
    assert_eq!(call.mock_return, Some(text("numbers")));
    assert_eq!(call.mock_returns(), [text("numbers"), text("music")]);
}

#[test]
fn a_component_goes_with_the_game_to_its_players() {
    let bundle = ProjectBundle::new(&game(TUNER, SCENE)).expect("a bundle");
    let loaded = Project::load(&bundle).expect("a game");
    assert_eq!(check(&loaded).diagnostics, []);
    assert!(loaded.project.extensions.calls.contains_key("ui:Tuner"));
}

#[test]
fn a_component_that_nobody_names_is_not_read() {
    let game = source("## start\n@ending done \"Done\"\n").with("ui/Tuner/component.json", TUNER);
    assert_eq!(findings(&game), Vec::<String>::new());
    let calls = load(&game).project.extensions.calls;
    assert!(!calls.contains_key("ui:Tuner"));
}

#[test]
fn a_reference_that_leads_nowhere_says_so() {
    let with = |components: &str, calls: &str| {
        let scene = "## start\n@ending done \"Done\"\n";
        let extensions = format!(r#"{{ "calls": {{ {calls} }}, "components": [{components}] }}"#);
        findings(&game(TUNER, scene).with("ui/extensions.json", extensions))
    };
    for outside in [
        "../component.json",
        "/etc/x.json",
        "C:\\\\x.json",
        "Tuner",
        "",
    ] {
        assert_only(
            &with(&format!(r#""{outside}""#), ""),
            "KRK-E001 ui/extensions.json:1:",
        );
    }
    assert_only(
        &with(r#""./Gone/component.json""#, ""),
        "KRK-E004 ui/extensions.json:1:34 there is no component `ui/Gone/component.json`",
    );
    let tuner = r#""./Tuner/component.json""#;
    assert_only(
        &with(&format!(r#"{tuner}, "Tuner/component.json""#), ""),
        "KRK-E001 ui/extensions.json:1:60 `Tuner/component.json` is named twice",
    );
    assert_only(
        &with(
            tuner,
            r#""ui:Tuner": { "kind": "ui", "module": "./NameInput.tsx" }"#,
        ),
        "KRK-E001 ui/Tuner/component.json:2:3 `ui:Tuner` is declared in `ui/extensions.json` already",
    );
}

#[test]
fn a_component_with_a_mistake_is_reported_where_it_is() {
    let with = |from: &str, to: &str| {
        assert!(TUNER.contains(from), "{from}");
        findings(&game(
            &TUNER.replace(from, to),
            "## start\n@ending done \"Done\"\n",
        ))
    };
    for (from, to, expected) in [
        (
            "\"kind\": \"bg\", ",
            "",
            "KRK-E001 ui/Tuner/component.json:8:5 `cover` of `ui:Tuner` needs a `kind`: `bg`",
        ),
        (
            "\"max\": 1, ",
            "",
            "KRK-E001 ui/Tuner/component.json:11:5 `gain` of `ui:Tuner` needs `min` and `max`",
        ),
        (
            "[1, 2,",
            "[\"one\", 2,",
            "KRK-E001 ui/Tuner/component.json:7:5 `night` of `ui:Tuner` is int, but one of its `options` is string",
        ),
        (
            "\"optional\": true, \"editor\": { \"control\": \"slider\", \"min\": 0, \"max\": 1, \"step\": 0.1, ",
            "\"editor\": { \"control\": \"switch\", ",
            "KRK-E001 ui/Tuner/component.json:11:5 `gain` of `ui:Tuner` has the control `switch`, which gives no float",
        ),
        (
            "\"returns_schema\"",
            "\"mock_return\": \"ship\", \"returns_schema\"",
            "KRK-E002 ui/Tuner/component.json:14:3 `ui:Tuner` may return `ship`, which its `results` leave out",
        ),
        (
            "\"value\": \"music\"",
            "\"value\": \"numbers\"",
            "KRK-E001 ui/Tuner/component.json:14:3 two `results` of `ui:Tuner` are `Music`",
        ),
        (
            "\"value\": \"music\"",
            "\"value\": 4",
            "KRK-E002 ui/Tuner/component.json:2:10 `ui:Tuner` returns string, but one of its `results` is int",
        ),
        (
            "\"id\"",
            "\"collections\": {}, \"id\"",
            "KRK-E001 ui/Tuner/component.json:2:15 unknown field `collections`",
        ),
    ] {
        assert_only(&with(from, to), expected);
    }
    let outside = with("./Tuner.tsx", "../NameInput.tsx");
    let expected = "must be inside the folder of its component";
    assert!(outside[0].contains(expected), "{outside:?}");
    // The module is looked for beside the file that names it.
    let gone = with("./Tuner.tsx", "./Gone.tsx");
    assert_only(
        &gone,
        "KRK-W001 ui/Tuner/component.json:2:10 no file for the module `ui:Tuner`",
    );
}

#[test]
fn what_an_argument_names_is_looked_for() {
    let call = |args: &str| {
        let scene = format!("## start\n@call ui:Tuner({args})\n@ending done \"Done\"\n");
        findings(&game(TUNER, &scene))
    };
    assert_eq!(
        call(r##"night=1, cover="roof", guest="rin", back="#start""##),
        Vec::<String>::new()
    );
    for (args, expected) in [
        (
            r#"night=1, cover="shed""#,
            "KRK-W001 scenes/main.scene.md:2:31 no file for the bg `shed`",
        ),
        (
            r#"night=1, guest="nri""#,
            "KRK-E004 scenes/main.scene.md:2:31 there is no character `nri`",
        ),
        (
            r##"night=1, back="#nowhere""##,
            "KRK-E003 scenes/main.scene.md:2:30 the scene `main` has no label `nowhere`",
        ),
        (
            r#"night=1, back="start""#,
            "KRK-E003 scenes/main.scene.md:2:30 `start` is no label",
        ),
    ] {
        assert_only(&call(args), expected);
    }
    // The picture belongs to the game, so an export has it.
    let scene = "## start\n@call ui:Tuner(night=1, cover=\"roof\")\n@ending done \"Done\"\n";
    let files = report(&game(TUNER, scene)).files;
    assert!(files["assets/bg/roof.webp"].contains(&AssetKind::Bg));
}

#[test]
fn hints_change_nothing_about_a_directive() {
    let plain = "beat:\n  params:\n    strength: 0.01\n    sound: thump\n  do:\n    - \"@camera shake={strength}\"\n    - \"@se {sound}\"\n";
    let hints = "  fields:\n    sound: { label: Sound, control: audio, kind: se }\n    strength: { control: slider, min: 0, max: 0.05, step: 0.005 }\n";
    let with = |yaml: &str| source(BEAT).with("directives.yaml", yaml);
    let hinted = format!("{plain}{hints}");
    let (before, after) = (load(&with(plain)).project, load(&with(&hinted)).project);
    assert_eq!(before.shorthands, after.shorthands);
    assert_eq!(
        before.scene("main").expect("a scene").ast,
        after.scene("main").expect("a scene").ast
    );
    let fields = &after.directive_fields["beat"];
    assert_eq!(fields.keys().collect::<Vec<_>>(), ["sound", "strength"]);
    assert_eq!(fields["sound"].kind, Some(AssetKind::Se));

    let found = |hint: &str| findings(&with(&format!("{plain}  fields:\n    {hint}\n")));
    for (hint, expected) in [
        ("sund: { label: Sound }", "`sund` is no parameter of it"),
        ("sound: { control: audio }", "`sound` needs a `kind`: `bgm`"),
        ("sound: { control: select }", "`sound` needs `options`"),
        (
            "strength: { control: slider, min: 1, max: 0 }",
            "`strength` has a `min` that is not below its `max`",
        ),
    ] {
        let found = found(hint);
        let expected = format!("in the `fields` of `@beat`: {expected}");
        let there = found.iter().any(|line| line.contains(&expected));
        assert!(there, "{found:?} without {expected}");
    }
}
