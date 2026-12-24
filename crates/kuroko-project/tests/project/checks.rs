use kuroko_project::{AssetKind, Project, ProjectBundle};
use kuroko_script::{Code, Diagnostic};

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

/// Rin with two outfits and two poses.
fn dressed_rin() -> String {
    crate::RIN.replace(
        "expressions:",
        "outfits: [casual, uniform]\nposes: [stand, lean]\nexpressions:\n  smile:\n    layers: [\"assets/chars/{outfit}/{pose}.png\", \"assets/chars/{pose}_smile.png\"]",
    )
}

#[test]
fn w001_every_outfit_and_pose_needs_its_pictures() {
    let source = source("## start\n@show rin/smile outfit=uniform\n@ending done\n")
        .with("characters/rin.yaml", dressed_rin())
        .with_asset("assets/chars/casual/stand.png")
        .with_asset("assets/chars/stand_smile.png");
    let report = report(&source);
    let [smile] = &report.unresolved[..] else {
        panic!("{:#?}", report.unresolved)
    };
    assert_eq!(smile.key, "rin/smile");
    assert_eq!(
        smile.expected,
        [
            "assets/chars/casual/lean.png",
            "assets/chars/lean_smile.png",
            "assets/chars/uniform/stand.png",
            "assets/chars/uniform/lean.png",
        ]
    );
}

#[test]
fn e004_outfits_and_poses_are_listed_on_the_card() {
    let at = |line: &str| {
        let scene = format!("## start\n{line}\n@ending done\n");
        let source = source(&scene).with("characters/rin.yaml", dressed_rin());
        let mut found = report(&source).diagnostics;
        found.retain(|found| found.code.as_str() != "KRK-W001");
        let line = |found: &Diagnostic| {
            let help = found.help.clone().unwrap_or_default();
            format!("{} | {help}", crate::line(found))
        };
        found.iter().map(line).collect::<Vec<_>>()
    };
    assert_eq!(at("@show rin/smile outfit=casual pose=lean"), [""; 0]);
    assert_eq!(
        at("@show rin/smile outfit=unifrom"),
        [
            "KRK-E004 scenes/main.scene.md:2:1 `rin` has no outfit `unifrom` | did you mean `uniform`?"
        ]
    );
    assert_eq!(
        at("@show rin/smile pose=kneeling_down"),
        [
            "KRK-E004 scenes/main.scene.md:2:1 `rin` has no pose `kneeling_down` | list it under `poses` in characters/rin.yaml"
        ]
    );
}

#[test]
fn e001_a_picture_changes_with_what_the_card_lists() {
    let card = |lines: &str| {
        let card = format!("id: rin\nname: Rin\n{lines}\n");
        findings(&source("## start\n@ending done\n").with("characters/rin.yaml", card))
    };
    for (lines, message) in [
        (
            "expressions: { a: \"assets/{outfit}.png\" }",
            "needs a list of `outfits`",
        ),
        (
            "expressions: { a: \"assets/{pose}.png\" }",
            "needs a list of `poses`",
        ),
        (
            "outfits: [x]\nexpressions: { a: \"assets/{outfits}.png\" }",
            "can have `{outfit}` and `{pose}`",
        ),
        ("outfits: [x, x]", "listed twice"),
        ("poses: [a b]", "not a valid pose name"),
    ] {
        let found = card(lines);
        assert!(
            found
                .iter()
                .any(|found| found.starts_with("KRK-E001") && found.contains(message)),
            "{lines}: {found:#?}"
        );
    }
}

#[test]
fn names_with_variables_are_checked_against_what_there_is() {
    let checked = |line: &str| {
        let source = source(&format!("## start\n{line}\n@ending done\n"))
            .with("characters/rin.yaml", dressed_rin())
            .with_asset("assets/chars/casual/stand.png")
            .with_asset("assets/chars/casual/lean.png")
            .with_asset("assets/chars/uniform/stand.png")
            .with_asset("assets/chars/uniform/lean.png")
            .with_asset("assets/chars/stand_smile.png")
            .with_asset("assets/chars/lean_smile.png");
        findings(&source)
    };
    // `roof` is a background, and the card has `uniform` and `smile`.
    for line in [
        "@bg {{player.name}}",
        "@bg r{{player.name}}f",
        "@show rin/{{player.name}} outfit=uni{{player.name}}",
        "**Rin** ({{player.name}}): Hi.",
    ] {
        assert_eq!(checked(line), [""; 0], "{line}");
    }
    for (line, message) in [
        (
            "@bg street_{{player.name}}",
            "KRK-W001 scenes/main.scene.md:2:1 no file for the bg `street_{{player.name}}`",
        ),
        (
            "@show rin/very_{{player.name}}",
            "no file for the sprite `rin/very_{{player.name}}`",
        ),
        (
            "@show rin outfit=ball_{{player.name}}",
            "`rin` has no outfit `ball_{{player.name}}`",
        ),
        (
            "@bg {{plyer.name}}",
            "KRK-E002 scenes/main.scene.md:2:1 undeclared variable `plyer.name`",
        ),
        ("@prop {{nothing}} clear", "undeclared variable `nothing`"),
        ("@bg {{items}}", "`items` is a list"),
    ] {
        let found = checked(line);
        assert!(
            found.iter().any(|found| found.contains(message)),
            "{line}: {found:#?}"
        );
    }
    let source = source("## start\n@bg {{player.name}}\n@ending done\n");
    assert_eq!(report(&source).variables["player.name"].len(), 1);
}

#[test]
fn a_game_has_an_icon() {
    let source = |icon: &str| {
        let game = format!("\"title\": \"Test\", \"icon\": \"{icon}\"");
        let manifest = crate::MANIFEST.replace("\"title\": \"Test\"", &game);
        source("## start\n@ending done\n").with("kuroko.json", manifest)
    };
    for wrong in ["icon.jpg", "assets/icon.svg"] {
        assert_only(&findings(&source(wrong)), "KRK-E001 kuroko.json:");
    }
    let named = source("assets/icon.png");
    assert_only(&findings(&named), "KRK-W001 kuroko.json:");
    assert_eq!(findings(&named.with_asset("assets/icon.png")), [""; 0]);
}

#[test]
fn the_gallery_and_the_music_room_speak_of_what_there_is() {
    let game = |extra: &str| {
        let manifest = crate::MANIFEST.replace(
            "\"persistent_variables\"",
            &format!("{extra},\n  \"persistent_variables\""),
        );
        source("## start\n@bgm theme\n@cg kiss_1 \"A\"\n@cg kiss_2 \"B\"\n@ending done\n")
            .with("kuroko.json", manifest)
            .with_asset("assets/audio/bgm/theme.ogg")
            .with_asset("assets/audio/bgm/title.ogg")
            .with_asset("assets/cg/kiss_1.png")
            .with_asset("assets/cg/kiss_2.png")
    };
    let whole = r#""gallery": { "groups": [{ "title": "A kiss", "cgs": ["kiss_1", "kiss_2"] }] },
  "music": { "theme": { "title": "Main theme", "composer": "A", "order": 1 }, "title": { "hidden": true } }"#;
    assert_eq!(findings(&game(whole)), [""; 0]);

    let wrong = r#""gallery": { "groups": [{ "cgs": ["kiss_1", "kiss_3"] }] }"#;
    let report = crate::report(&game(wrong));
    let found: Vec<_> = report.diagnostics.iter().map(crate::line).collect();
    assert_only(&found, "KRK-");
    assert!(
        found[0].contains("kuroko.json")
            && found[0].contains("no script shows the picture `kiss_3`")
    );
    assert!(
        report.diagnostics[0]
            .help
            .as_deref()
            .unwrap()
            .contains("did you mean")
    );
    for (extra, expected) in [
        (
            r#""music": { "thene": {} }"#,
            "no script plays the music `thene`",
        ),
        (
            r#""gallery": { "groups": [{ "cgs": [] }] }"#,
            "at least one picture",
        ),
        (
            r#""gallery": { "groups": [{ "cgs": ["kiss_1"] }, { "cgs": ["kiss_1"] }] }"#,
            "the picture `kiss_1` is in the gallery twice",
        ),
    ] {
        let found = findings(&game(extra));
        assert!(found.len() == 1 && found[0].contains(expected), "{found:?}");
    }
}

#[test]
fn the_map_and_the_replays_speak_of_labels_there_are() {
    let game = |extra: &str| {
        let manifest = crate::MANIFEST.replace(
            "\"persistent_variables\"",
            &format!("{extra},\n  \"persistent_variables\""),
        );
        let body = "## start\nOne.\n@call #aside\n\n## kiss\nTwo.\n\n## after\nThree.\n@ending done\n\n\
                    ## aside\nFour.\n@return\n";
        source(body).with("kuroko.json", manifest)
    };
    let whole = r#""flowchart": { "show": "full", "hidden": ["main#aside"] },
  "replays": [{ "title": "A kiss", "scene": "main", "first": "kiss" },
    { "title": "All", "scene": "main", "first": "start", "last": "after", "variables": { "mood": 2 } }]"#;
    assert_eq!(findings(&game(whole)), [""; 0]);
    let replay = |rest: &str| {
        format!(r#""replays": [{{ "title": "A kiss", "scene": "main", "first": "kiss"{rest} }}]"#)
    };
    for (extra, expected) in [
        (
            r#""flowchart": { "show": "full", "hidden": ["main#asid"] }"#.to_owned(),
            "there is no label `main#asid` to leave out of the map",
        ),
        (
            replay(r#", "last": "kis""#),
            "the replay `A kiss` needs a label `main#kis`",
        ),
        (
            replay(r#", "last": "start""#),
            "no way leads from `main#kiss` to `main#start`",
        ),
        // One comes back from there, and the story does not go on.
        (
            replay(r#", "last": "aside""#),
            "no way leads from `main#kiss` to `main#aside`",
        ),
        (
            replay(r#", "variables": { "moody": 1 }"#),
            "the story has no variable `moody`",
        ),
        (
            replay(r#", "variables": { "mood": "bad" }"#),
            "`mood` is declared float, but this is string",
        ),
    ] {
        let found = findings(&game(&extra));
        assert!(found.len() == 1 && found[0].contains(expected), "{found:?}");
    }
}

#[test]
fn a_report_has_the_files_a_game_uses() {
    let manifest = crate::MANIFEST.replace(
        "\"persistent_variables\"",
        "\"music\": { \"hidden\": {} },\n  \"persistent_variables\"",
    );
    let body = "## start\n@bg roof\n@bg street_{{mood}} transition=rule(\"clock\")\n\
        **Rin**: Hi.\n@ending done\n";
    let used = [
        "assets/audio/bgm/hidden.ogg",
        "assets/audio/bgm/title.ogg",
        "assets/bg/roof.png",
        "assets/bg/street_1.png",
        "assets/bg/street_2.png",
        "assets/bg/title.png",
        "assets/effects/ripple.wgsl",
        "assets/fonts/Lora.ttf",
        "assets/masks/clock.png",
    ];
    let unused = [
        "assets/bg/stret_1.png",
        "assets/cg/roof.png",
        "assets/fonts/readme.txt",
        "assets/notes.txt",
    ];
    let mut game = source(body).with("kuroko.json", manifest);
    for file in used.iter().chain(&unused) {
        game = game.with_asset(*file);
    }
    let report = report(&game);
    let mut files: Vec<_> = report.files.keys().map(String::as_str).collect();
    files.retain(|file| !file.starts_with("assets/chars/"));
    assert_eq!(files, used);
    let kinds = &report.files["assets/bg/roof.png"];
    assert_eq!(kinds.iter().collect::<Vec<_>>(), [&AssetKind::Bg]);
}

#[test]
fn what_is_said_about_shipping_is_checked() {
    let game = |extra: &str| {
        let game = format!("\"title\": \"Test\", {extra}");
        let manifest = crate::MANIFEST.replace("\"title\": \"Test\"", &game);
        source("## start\n@ending done\n")
            .with("kuroko.json", manifest)
            .with_asset("assets/maps/a.png")
    };
    let key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    for sound in [
        r#""export": { "keep": ["assets/maps/*"], "webp": true, "pack": true }"#.to_owned(),
        format!(r#""updates": {{ "public_key": "{key}" }}"#),
        format!(r#""updates": {{ "public_key": "{key}", "github": "someone/a.game" }}"#),
        format!(
            r#""updates": {{ "public_key": "{key}", "url": "https://a.example/latest.json" }}"#
        ),
    ] {
        assert_eq!(findings(&game(&sound)), [""; 0], "{sound}");
    }
    for (wrong, says) in [
        (
            r#""export": { "keep": ["ui/*"] }"#.to_owned(),
            "is not in `assets/`",
        ),
        (
            r#""export": { "keep": ["assets/map/*"] }"#.to_owned(),
            "no file is called `assets/map/*`",
        ),
        (
            r#""updates": { "github": "someone/game" }"#.to_owned(),
            "updates need a `public_key`",
        ),
        (
            r#""updates": { "public_key": "secret" }"#.to_owned(),
            "no key that `kuroko keys` made",
        ),
        (
            format!(r#""updates": {{ "public_key": "{key}", "url": "http://a.example" }}"#),
            "over `https://`",
        ),
        (
            format!(r#""updates": {{ "public_key": "{key}", "github": "game" }}"#),
            "`owner/repository`",
        ),
    ] {
        let found = findings(&game(&wrong));
        assert!(found.len() == 1 && found[0].contains(says), "{found:?}");
    }
}

#[test]
fn w001_effects() {
    let source =
        source("## start\n@fx rain\n@fx ripple\n@fx vignete\n@fx rippel clear\n@ending done\n")
            .with(
                "assets/effects/ripple.wgsl",
                "fn shade(uv: vec2f) -> vec4f {}",
            );
    let report = report(&source);
    let help = |key: &str| {
        let found = report.diagnostics.iter().find(|d| d.message.contains(key));
        found.unwrap().help.clone().unwrap()
    };
    assert_eq!(report.unresolved.len(), 2);
    assert_eq!(
        help("vignete"),
        "did you mean `vignette`? Otherwise add assets/effects/vignete.wgsl, \
         assets/particles/vignete.yaml"
    );
    assert!(help("rippel").starts_with("did you mean `ripple`?"));

    let project = Project::load(&source).unwrap().project;
    let programs = project.effect_programs();
    assert!(programs["ripple"].ends_with("fn shade(uv: vec2f) -> vec4f {}"));
    // The web has the text in its bundle.
    let bundle = ProjectBundle::new(&source).unwrap();
    assert_eq!(
        Project::load(&bundle).unwrap().project.effect_programs(),
        programs
    );
}

#[test]
fn what_a_game_stages_itself_is_looked_at() {
    let source = source(
        "## start\n@bg a transition=ink\n@bg b transition=disolve(1s)\n@fx leaves\n\
         @fx leaves on=rin\n@animate rin nod\n@animate camera nod\n@animate rin nood\n\
         @animate prop:lamp stop\n@ending done\n",
    )
    .with(
        "assets/transitions/ink.wgsl",
        "fn shade(uv: vec2f) -> vec4f {}",
    )
    .with("assets/particles/leaves.yaml", "pictures: [leaf.png]")
    .with(
        "animations/nod.yaml",
        "tracks: { rotate: [{ at: 1s, value: 5 }], opacity: [{ at: 1s, value: 0.1 }] }",
    );
    let found = findings(&source).join("\n");
    for says in [
        "3:1 no file for the transition `disolve`; a dissolve stands in",
        "5:1 `leaves` falls over the whole stage, not `rin`",
        "7:1 the camera does not follow the `opacity` of `nod`",
        "8:1 there is no animation `nood`",
        "no file for the particle `assets/particles/leaf.png`",
    ] {
        assert!(found.contains(says), "{says}\n{found}");
    }
    assert!(!found.contains("ink") && !found.contains(":6:"), "{found}");
    let report = report(&source);
    let meant = report.diagnostics.iter().filter_map(|d| d.help.as_deref());
    assert!(
        meant
            .into_iter()
            .any(|help| help.contains("did you mean `dissolve`?"))
    );
    // The web has all of it in its bundle.
    let bundle = ProjectBundle::new(&source).unwrap();
    let project = Project::load(&bundle).unwrap().project;
    assert!(project.transitions().contains_key("ink"));
    assert!(project.animations().contains_key("nod") && project.is_particles("leaves"));
}

#[test]
fn w001_props() {
    let report = report(&source(
        "## start\n@prop lantern \"A paper lantern\" at=(0.4, 0.7)\n@prop lantern at=left\n@prop lantern clear\n@ending done\n",
    ));
    let [lantern] = &report.unresolved[..] else {
        panic!("{:#?}", report.unresolved)
    };
    assert_eq!(lantern.kind, AssetKind::Prop);
    assert_eq!(lantern.description.as_deref(), Some("A paper lantern"));
    assert_eq!(lantern.expected, ["assets/props/lantern.png"]);
    assert_eq!(lantern.refs.len(), 2);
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

#[test]
fn a_layout_has_parts_at_places_they_can_be_at() {
    let look = |layout: &str| {
        let theme = format!("{{ \"preset\": \"glass-light\", \"layout\": {layout} }}");
        findings(&source("## start\n@ending done\n").with("theme.json", theme))
    };
    let right = r#"{
        "title": { "anchor": "top", "offset": [0, 40], "width": 900 },
        "nameplate": { "anchor": "top-right", "offset": [24, 0] },
        "menu": { "anchor": "right", "width": 240 }
    }"#;
    assert_eq!(look(right), Vec::<String>::new());
    for (layout, problem) in [
        (r#"{ "title": { "width": 20 } }"#, "between 80 and 2400"),
        (r#"{ "choices": { "offset": [0, 4000] } }"#, "at most 1280"),
        (r#"{ "nameplate": { "anchor": "bottom" } }"#, "is one of"),
        (r#"{ "nameplate": { "width": 200 } }"#, "it has no `width`"),
        (r#"{ "menu": { "offset": [1, 1] } }"#, "it has no `offset`"),
        (r#"{ "titel": {} }"#, "titel"),
        (r#"{ "title": { "anchor": "middle" } }"#, "middle"),
    ] {
        let found = look(layout);
        let [only] = &found[..] else {
            panic!("{layout}: {found:#?}")
        };
        assert!(only.contains(problem), "{only}");
    }
}

#[test]
fn a_model_stands_in_for_the_pictures() {
    let game = |file: &str, more: &str| {
        let card = format!(
            "id: rin\nname: Rin\nmodel:\n  file: {file}\n{more}expressions:\n  normal: assets/chars/rin.png\n  \
             smile: assets/chars/rin_smile.png\n"
        );
        source("## start\n@show rin/smile\n@ending done\n").with("characters/rin.yaml", card)
    };
    // Every player shows those of Inochi2D: no picture is needed.
    let everywhere = game("assets/models/rin.inp", "  idle: breathe\n")
        .with_asset("assets/models/rin.inp")
        .with_asset("assets/models/other.inp");
    let everywhere = report(&everywhere);
    assert_eq!(everywhere.diagnostics, []);
    assert!(everywhere.files.contains_key("assets/models/rin.inp"));
    assert!(!everywhere.files.contains_key("assets/models/other.inp"));

    // The others need the pictures, and everything in the folder goes along.
    let live2d = game("assets/models/rin/rin.model3.json", "")
        .with_asset("assets/models/rin/rin.model3.json")
        .with_asset("assets/models/rin/rin.moc3")
        .with_asset("assets/models/rin/2048/texture_00.png");
    let live2d = report(&live2d);
    let missing: Vec<_> = live2d.unresolved.iter().map(|one| &one.key[..]).collect();
    assert_eq!(missing, ["rin/normal", "rin/smile"]);
    let models = live2d
        .files
        .keys()
        .filter(|file| file.starts_with("assets/models/"));
    assert_eq!(models.count(), 3);

    assert_only(
        &findings(&game("assets/models/lost.inp", ""))[..1],
        "KRK-W001 characters/rin.yaml:3:1 no file for the model `rin`; the picture of the card stands in",
    );
    for (file, more, what) in [
        ("assets/models/rin.moc3", "", "is no model"),
        (
            "assets/models/rin.inp",
            "  expressions: { grin: wave }\n",
            "the card has no expression `grin`",
        ),
        (
            "assets/models/rin.inp",
            "  poses: { lean: wave }\n",
            "the card has no pose `lean`",
        ),
        (
            "assets/models/rin.inp",
            "  motions: [wave]\n",
            "unknown field `motions`",
        ),
    ] {
        let found = findings(&game(file, more).with_asset(file));
        assert!(
            found
                .iter()
                .any(|one| one.contains("KRK-E001") && one.contains(what)),
            "{found:#?}"
        );
    }
}
