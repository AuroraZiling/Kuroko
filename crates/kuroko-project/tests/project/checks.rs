use kuroko_script::Code;

use crate::{assert_only, findings, report, scene_findings, source};

#[test]
fn a_sound_project_has_no_findings() {
    let body = "@bg roof transition=dissolve(0.8s)\n@show rin at=left enter=fade(0.3s)\n\
        **Rin-chan** (normal): Hi, {{player.name}}.\n\n\
        @call ui:NameInput(max=12) -> player.name\n@set affection.rin += 1\n@set mood *= 2\n\
        @set items += [\"key\"]\n@set persistent.cleared = true\n\
        @if affection.rin >= 1 && contains(items, \"key\")\nGood.\n@endif\n";
    assert_eq!(scene_findings(body), Vec::<String>::new());
}

#[test]
fn e001_syntax_is_located() {
    let found = scene_findings("@bg roof tranistion=dissolve\n\n**rin**: hi");
    assert_only(&found, "KRK-E001 scenes/main.scene.md:2:10 ");
}

#[test]
fn e002_undeclared_variables_everywhere() {
    for body in [
        "@set affection.rni = 1",
        "@if affection.rni > 1\nx\n@endif",
        "Hello {{affection.rni}}.",
        "@choice\n- a [if: affection.rni > 1] -> @jump #start",
        "@choice\n- a [disabled_if: affection.rni > 1] -> @jump #start",
        "@choice\n- a -> @set affection.rni = 1; @jump #start",
        "@call ui:NameInput(max=affection.rni)",
        "@call ui:NameInput(max=1) -> affection.rni",
    ] {
        let report = report(&source(&format!("## start\n{body}\n\n@ending done\n")));
        let [found] = &report.diagnostics[..] else {
            panic!("{body}: {:#?}", report.diagnostics)
        };
        assert_eq!(found.code, Code::Variable, "{body}");
        assert_eq!(
            found.help.as_deref(),
            Some("did you mean `affection.rin`?"),
            "{body}"
        );
    }
    let found = report(&source(
        "## start\n@set persistent.other = true\n@ending done\n",
    ));
    let help = found.diagnostics[0].help.as_deref().unwrap();
    assert!(help.contains("persistent_variables"), "{help}");
}

#[test]
fn the_lines_that_have_to_do_with_a_variable() {
    let report = report(&source(
        "## start\nThe mood was met. {{player.name}}.\n\n@set mood = mood * 2\n\
         @if met && mood > 1\nx\n@endif\n@call ui:NameInput(max=1) -> player.name\n\
         @choice\n- a [if: met] -> @set mood = 1; @jump #start\n",
    ));
    let lines = |variable: &str| -> Vec<u32> {
        let uses = report.variables.get(variable);
        uses.into_iter().flatten().map(|place| place.line).collect()
    };
    // Not the words that only read like one, and a line once.
    assert_eq!(lines("mood"), [4, 5, 10]);
    assert_eq!(lines("met"), [5, 10]);
    assert_eq!(lines("player.name"), [2, 8]);
    assert_eq!(lines("affection.rin"), [0; 0]);
}

#[test]
fn e002_type_mismatches() {
    for (body, at, message) in [
        (
            "@set met = 1",
            "2:12",
            "`met` is declared bool, but this is int",
        ),
        (
            "@set affection.rin = 1.5",
            "2:22",
            "`affection.rin` is declared int, but this is float",
        ),
        (
            "@set affection.rin *= 1.5",
            "2:23",
            "`affection.rin` is declared int, but this is float",
        ),
        (
            "@set met += 1",
            "2:13",
            "`+=` does not apply to bool and int",
        ),
        (
            "@set affection.rin += \"a\"",
            "2:23",
            "`+=` does not apply to int and string",
        ),
        (
            "@if affection.rin\nx\n@endif",
            "2:5",
            "a condition is a bool, this is int",
        ),
        (
            "@if met > 1\nx\n@endif",
            "2:5",
            "`>` does not apply to bool and int",
        ),
        (
            "@call ui:NameInput(max=\"a\")",
            "2:24",
            "`max` of `ui:NameInput` is int, but this is string",
        ),
        (
            "@call ui:NameInput(max=1, mx=1)",
            "2:30",
            "`ui:NameInput` has no argument `mx`",
        ),
        (
            "@call ui:NameInput()",
            "2:1",
            "`ui:NameInput` needs the argument `max`",
        ),
        (
            "@call ui:NameInput(max=1) -> met",
            "2:1",
            "`met` is declared bool, but `ui:NameInput` returns string",
        ),
        (
            "@call logic:log() -> met",
            "2:1",
            "`logic:log` returns nothing to store in `met`",
        ),
    ] {
        let expected = format!("KRK-E002 scenes/main.scene.md:{at} {message}");
        assert_only(&scene_findings(body), &expected);
    }
}

#[test]
fn e003_invalid_jumps() {
    assert_only(
        &scene_findings("@choice\n- a -> @jump #strat\n- b -> @jump #start"),
        "KRK-E003 scenes/main.scene.md:3:8 the scene `main` has no label `strat`",
    );
    assert_only(
        &scene_findings("@if met\n@jump other#start\n@endif"),
        "KRK-E003 scenes/main.scene.md:3:1 there is no scene `other`",
    );
}

#[test]
fn e003_a_missing_entry() {
    let manifest =
        crate::MANIFEST.replace("\"entry_scene\": \"main\"", "\"entry_scene\": \"mian\"");
    let found = findings(&source("## start\n@ending done\n").with("kuroko.json", manifest));
    assert!(
        found[0].starts_with("KRK-E003 kuroko.json:6:3 there is no scene `mian`"),
        "{found:?}"
    );

    let found = findings(&source("## begin\n@ending done\n"));
    assert!(
        found[0]
            .starts_with("KRK-E003 kuroko.json:1:1 `scenes/main.scene.md` has no label `start`")
    );
}

#[test]
fn e004_unknown_characters_and_calls() {
    for (body, message) in [
        ("**Rni**: hi", "2:3 there is no character `Rni`"),
        ("@show rni", "2:1 there is no character `rni`"),
        ("@move rni at=left", "2:1 there is no character `rni`"),
        ("@hide rni", "2:1 there is no character `rni`"),
        (
            "Wait{do: @show rni} what",
            "2:10 there is no character `rni`",
        ),
        (
            "@call ui:Map()",
            "2:1 ui/extensions.json does not register `ui:Map`",
        ),
    ] {
        assert_only(
            &scene_findings(body),
            &format!("KRK-E004 scenes/main.scene.md:{message}"),
        );
    }
}

#[test]
fn w001_missing_assets_are_reported_once_and_listed_with_every_use() {
    let scene =
        "## start\n@bg shrine \"Torii gate\"\n@bgm theme\n\nHi.\n\n@bg shrine\n@ending done\n";
    let report = report(&source(scene));
    let found: Vec<_> = report.diagnostics.iter().map(crate::line).collect();
    assert_eq!(
        found,
        [
            "KRK-W001 scenes/main.scene.md:2:1 no file for the bg `shrine`; a placeholder stands in (Torii gate)",
            "KRK-W001 scenes/main.scene.md:3:1 no file for the bgm `theme`; a placeholder stands in",
        ]
    );
    assert!(report.is_playable());
    let shrine = &report.unresolved[0];
    assert_eq!(shrine.expected, ["assets/bg/shrine.png"]);
    assert_eq!(
        shrine.refs.iter().map(|at| at.line).collect::<Vec<_>>(),
        [2, 7]
    );
}

#[test]
fn w001_a_mask_is_one_asset_however_it_is_written() {
    let scene = "## start\n@bg roof transition=rule(\"masks/clock.png\", 1s)\n\nHi.\n\n\
        @bg roof transition=rule(\"clock\")\n@ending done\n";
    let report = report(&source(scene));
    let found: Vec<_> = report.diagnostics.iter().map(crate::line).collect();
    assert_eq!(
        found,
        ["KRK-W001 scenes/main.scene.md:2:1 no file for the mask `clock`; a dissolve stands in"]
    );
    let [clock] = &report.unresolved[..] else {
        panic!("{:#?}", report.unresolved)
    };
    assert_eq!(clock.expected, ["assets/masks/clock.png"]);
    assert_eq!(clock.refs.len(), 2);
}

#[test]
fn w001_expressions() {
    assert_only(
        &scene_findings("@show rin/angry"),
        "KRK-W001 scenes/main.scene.md:2:1 no file for the sprite `rin/angry`",
    );
    let card = format!(
        "{}  crying:\n    placeholder: \"Holding back tears\"\n",
        crate::RIN
    );
    let source =
        source("## start\n@show rin/crying\n@ending done\n").with("characters/rin.yaml", card);
    assert_only(
        &findings(&source),
        "KRK-W001 characters/rin.yaml:6:3 no file for the sprite `rin/crying`; a placeholder stands in (Holding back tears)",
    );
}

#[test]
fn w002_and_w003_flow() {
    let found = findings(&source(
        "## start\n@jump #end\n\n## lost | Lost\nText.\n\n## end\nText.\n",
    ));
    assert_eq!(
        found,
        [
            "KRK-W002 scenes/main.scene.md:4:1 nothing leads to the label `lost`",
            "KRK-W003 scenes/main.scene.md:7:1 the story can stop at the end of `end` without an ending",
        ]
    );
}

#[test]
fn w004_long_beats() {
    let found = scene_findings(&"很长".repeat(80));
    assert_only(&found, "KRK-W004 scenes/main.scene.md:2:1 ");
}

#[test]
fn the_same_beat_id_twice() {
    let found = scene_findings("<!-- @id a -->\nOne.\n\n<!-- @id a -->\nTwo.");
    assert_only(
        &found,
        "KRK-E001 scenes/main.scene.md:5:1 the beat id `a` is already used at scenes/main.scene.md:2",
    );
}
