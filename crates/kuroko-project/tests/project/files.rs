use kuroko_project::{
    CallKind, DialoguePosition, ExpressionSource, FitMode, HudPosition, LoadError, MemorySource,
    Project, ProjectBundle, ProjectSource,
};
use kuroko_script::{Value, ValueType};

use crate::{MANIFEST, RIN, assert_only, findings, load, source};

const SCENE: &str = "## start\n@ending done\n";

/// The files of the frozen contract, as the plan writes them.
#[test]
fn the_contract_examples_load() {
    let manifest = r#"{
      "$schema": "https://kuroko.dev/schemas/kuroko.v1.json",
      "schema_version": 1, "id": "com.example.rainy-rooftop",
      "title": "Promise on the Sunset Rooftop", "version": "0.1.0",
      "entry_scene": "main", "entry_label": "start",
      "stage": { "width": 1920, "height": 1080, "fit_mode": "cover_safe", "auto_formation": true,
        "auto_speaker_focus": true, "dim_non_speaker_brightness": 0.72 },
      "audio": { "voice_ducking_db": -6.0, "voice_interrupt_on_advance": true },
      "variables": { "player.name": { "type": "string", "default": "Yuma" },
        "affection.rin": { "type": "int", "default": 0 } },
      "persistent_variables": { "true_end_cleared": { "type": "bool", "default": false } },
      "locales": { "default": "zh-CN", "supported": ["zh-CN"] }
    }"#;
    let card = r##"
id: rin
name: Rin
aliases: ["Rin", "Rin-chan"]
theme_color: "#f472b6"
voice_gain: 1.0
facing: right          # comment
anchor: [0.5, 1.0]
default_scale: 1.0
profile: |
  Sharp-tongued classmate.
expressions:
  normal: "assets/chars/rin_normal.png"
  crying:
    placeholder: "Holding back tears"
  school_shy:
    layers:
      - "assets/chars/rin/body.png"
      - "assets/chars/rin/face.png"
"##;
    let theme = r##"{
      "preset": "glass-light",
      "tokens": { "accent": "#ec4899", "dialogue_bg": "rgba(18, 18, 24, 0.78)", "dialogue_text": "#f8fafc",
        "nameplate_bg": "#ec4899", "radius_px": 14, "backdrop_blur_px": 16 },
      "typography": { "font_family": "sans", "dialogue_font_size": 22, "line_height": 1.6 },
      "hud": { "enabled": true, "position": "top-right",
        "items": [{ "label": "Affection", "expr": "affection.rin" }] }
    }"##;
    let source = source(SCENE)
        .with("kuroko.json", manifest)
        .with("characters/rin.yaml", card)
        .with("theme.json", theme)
        .with(
            "world/lore.md",
            "---\ntags: [school]\nkeywords: [rooftop, promise]\n---\n# The Rooftop\n\nOld.\n",
        );
    let loaded = load(&source);
    assert_eq!(loaded.diagnostics, []);
    let project = loaded.project;
    assert_eq!(project.manifest.stage.fit_mode, FitMode::CoverSafe);
    assert_eq!(
        project
            .manifest
            .variable_type("persistent.true_end_cleared"),
        Some(ValueType::Bool)
    );
    let rin = project.cast.resolve("Rin-chan").unwrap();
    assert_eq!(rin.default_expression(), Some("normal"));
    assert!(
        matches!(&rin.expressions["school_shy"], ExpressionSource::Layers { layers } if layers.len() == 2)
    );
    assert_eq!(project.theme.hud.position, HudPosition::TopRight);
    assert_eq!(project.extensions.calls["ui:NameInput"].kind, CallKind::Ui);
    let lore = &project.lore[0];
    assert_eq!(
        (lore.title.as_str(), lore.keywords.len()),
        ("The Rooftop", 2)
    );
}

#[test]
fn a_directory_without_a_manifest_is_no_project() {
    assert!(matches!(
        Project::load(&MemorySource::new()),
        Err(LoadError::NotAProject)
    ));
}

#[test]
fn a_broken_manifest_is_located() {
    let source = MemorySource::new().with(
        "kuroko.json",
        "{\n  \"schema_version\": 1,\n  \"titel\": 3\n}",
    );
    let Err(LoadError::Manifest(diagnostic)) = Project::load(&source) else {
        panic!()
    };
    assert_eq!((diagnostic.line, diagnostic.code.as_str()), (3, "KRK-E001"));
    assert!(
        diagnostic.message.contains("titel"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn manifest_values_are_validated() {
    let with = |from: &str, to: &str| {
        assert!(MANIFEST.contains(from));
        findings(&source(SCENE).with("kuroko.json", MANIFEST.replace(from, to)))
    };
    assert_only(
        &with("com.example.test", "test"),
        "KRK-E001 kuroko.json:3:3 `test` is not a reverse-DNS id",
    );
    assert_only(
        &with("\"schema_version\": 1", "\"schema_version\": 9"),
        "KRK-E001 kuroko.json:2:3 schema version 9",
    );
    assert_only(
        &with(
            "\"met\": { \"type\": \"bool\", \"default\": false",
            "\"met\": { \"type\": \"bool\", \"default\": 3",
        ),
        "KRK-E002 kuroko.json:11:5 `met` is declared bool, but its default is int",
    );
    assert_only(
        &with("\"met\"", "\"my var\""),
        "KRK-E001 kuroko.json:11:5 `my var` is not a valid variable name",
    );
}

#[test]
fn defaults_take_their_declared_type() {
    let project = load(&source(SCENE)).project;
    assert_eq!(
        project.manifest.variables["mood"].default,
        Value::Float(1.0)
    );
}

#[test]
fn cards_are_validated() {
    let with = |card: String| findings(&source(SCENE).with("characters/rin.yaml", card));
    assert_only(
        &with(RIN.replace("id: rin", "id: rni")),
        "KRK-E001 characters/rin.yaml:1:1 the file of character `rni`",
    );
    assert_only(
        &with(format!("{RIN}theme_color: pink\n")),
        "KRK-E001 characters/rin.yaml:6:1 `pink` is not",
    );
    let found = with("id: rin\nname: Rin\ncolour: red\n".to_owned());
    assert!(
        found[0].starts_with("KRK-E001 characters/rin.yaml:3:"),
        "{found:?}"
    );
    let found = findings(&source(SCENE).with("characters/sora.yaml", "id: sora\nname: 凛\n"));
    assert_only(
        &found,
        "KRK-E001 characters/sora.yaml:2:7 `凛` already means the character `rin`",
    );
}

#[test]
fn themes_are_validated_and_resolved() {
    let with = |theme: &str| findings(&source(SCENE).with("theme.json", theme));
    assert_only(
        &with(r#"{ "preset": "glass-lihgt" }"#),
        "KRK-E001 theme.json:1:3 unknown preset",
    );
    assert_only(
        &with(r#"{ "tokens": { "accent": "pink" } }"#),
        "KRK-E001 theme.json:1:15 `pink`",
    );
    assert_only(
        &with(r#"{ "hud": { "items": [{ "label": "A", "expr": "nope" }] } }"#),
        "KRK-E002 theme.json:1:47 in the HUD's `A`: undeclared variable `nope`",
    );

    let theme = r##"{ "preset": "paper-novel", "tokens": { "accent": "#123456" } }"##;
    let resolved = load(&source(SCENE).with("theme.json", theme))
        .project
        .theme
        .resolve();
    assert_eq!(
        (resolved.accent.as_str(), resolved.radius_px),
        ("#123456", 6.0)
    );
}

#[test]
fn a_theme_names_fonts_and_pictures_of_the_game() {
    let theme = r##"{
      "typography": { "font_family": "assets/fonts/Lora.ttf", "title_font_family": "Display.woff2" },
      "menu": { "background": "#102030" },
      "dialogue": { "position": "top", "lines": 4 },
      "boxes": {
        "dialogue": { "image": "box", "slice_px": 24 },
        "choice": { "image": "assets/ui/choice.png" } } }"##;
    let game = source(SCENE).with("theme.json", theme);
    assert_eq!(
        findings(&game),
        [
            "KRK-W001 theme.json:2:39 no file for the font `assets/fonts/Lora.ttf`; the system's stands in",
            "KRK-W001 theme.json:2:85 no file for the font `Display.woff2`; the system's stands in",
            "KRK-W001 theme.json:6:33 no file for the box picture `box`; the preset's box stands in",
            "KRK-W001 theme.json:7:31 no file for the box picture `assets/ui/choice.png`; the preset's box stands in",
        ]
    );
    // What is not there gives way to what the preset has.
    let look = load(&game).project.look();
    assert_eq!(
        (look.font_family.as_str(), look.title_font_family.as_str()),
        ("sans", "sans")
    );
    assert_eq!((look.boxes.dialogue, look.boxes.choice), (None, None));
    assert_eq!(look.dialogue_position, DialoguePosition::Top);

    let game = game
        .with_asset("assets/fonts/Lora.ttf")
        .with_asset("assets/fonts/Display.woff2")
        .with_asset("assets/ui/box.png")
        .with_asset("assets/ui/choice.png");
    assert_eq!(findings(&game), Vec::<String>::new());
    let look = load(&game).project.look();
    assert_eq!(look.font_family, "assets/fonts/Lora.ttf");
    assert_eq!(look.title_font_family, "assets/fonts/Display.woff2");
    let shown = look.boxes.dialogue.expect("a box");
    assert_eq!(
        (shown.image.as_str(), shown.slice_px),
        ("assets/ui/box.png", 24.0)
    );

    let with = |theme: &str| findings(&source(SCENE).with("theme.json", theme));
    assert_only(
        &with(r#"{ "menu": { "card": "pink" } }"#),
        "KRK-E001 theme.json:1:13 `pink`",
    );
    assert_only(
        &with(r#"{ "dialogue": { "lines": 40 } }"#),
        "KRK-E001 theme.json:1:17 `lines` is between 1 and 12",
    );
}

#[test]
fn a_theme_makes_text_readable_and_the_interface_heard() {
    let theme = r##"{
      "tokens": { "read_text": "#94a3b8" },
      "typography": { "reader_fonts": ["serif", "assets/fonts/Lexend.ttf"],
        "shadow": { "color": "rgba(0, 0, 0, 0.8)" }, "outline": { "color": "#000000" } },
      "sounds": { "move": "ui/tick", "press": "ui/press" } }"##;
    let game = source(SCENE).with("theme.json", theme);
    assert_eq!(
        findings(&game),
        [
            "KRK-W001 theme.json:3:50 no file for the font `assets/fonts/Lexend.ttf`; the system's stands in",
            "KRK-W001 theme.json:5:28 no file for the se `ui/tick`; a placeholder stands in",
            "KRK-W001 theme.json:5:48 no file for the se `ui/press`; a placeholder stands in",
        ]
    );
    let look = load(&game).project.look();
    assert_eq!(look.reader_fonts, ["serif"], "only what can be read in");
    assert_eq!((look.sounds.over, look.sounds.press), (None, None));
    let shadow = look.shadow.expect("a shadow");
    assert_eq!((shadow.x, shadow.y, shadow.blur), (0.0, 1.0, 3.0));
    assert_eq!(look.outline.expect("an outline").width, 1.5);
    assert_eq!(look.read_text.as_deref(), Some("#94a3b8"));

    let game = game
        .with_asset("assets/fonts/Lexend.ttf")
        .with_asset("assets/audio/se/ui/tick.ogg")
        .with_asset("assets/audio/se/ui/press.wav");
    assert_eq!(findings(&game), [""; 0]);
    let look = load(&game).project.look();
    assert_eq!(look.reader_fonts, ["serif", "assets/fonts/Lexend.ttf"]);
    let sounds = look.sounds;
    assert_eq!(sounds.over.as_deref(), Some("assets/audio/se/ui/tick.ogg"));
    assert_eq!(sounds.close, None);

    // Without any of it a theme says what it said before.
    let plain = load(&source(SCENE)).project.look();
    assert!(plain.reader_fonts.is_empty() && plain.read_text.is_none());
    assert_eq!(
        (plain.shadow, plain.glow, plain.outline),
        (None, None, None)
    );

    let with = |theme: &str| findings(&source(SCENE).with("theme.json", theme));
    for (typography, expected) in [
        (r#""shadow": { "color": "black" }"#, "`black` is neither"),
        (
            r##""glow": { "color": "#ffffff", "blur": 90 }"##,
            "a length of `glow` is between 0 and 40",
        ),
        (
            r##""outline": { "color": "#ffffff", "width": 0 }"##,
            "a length of `outline` is between 0.5 and 6",
        ),
        (
            r##""shadow": { "color": "#000000" }, "glow": { "color": "#ffffff" }"##,
            "text has a shadow or a glow, not both",
        ),
    ] {
        let found = with(&format!(r#"{{ "typography": {{ {typography} }} }}"#));
        assert!(found.len() == 1 && found[0].contains(expected), "{found:?}");
    }
}

#[test]
fn a_playtest_has_every_result_once() {
    let calls = r#"{ "calls": {
        "logic:a": { "kind": "logic", "module": "./a.ts", "returns_schema": { "type": "bool" }, "mock_return": false },
        "logic:b": { "kind": "logic", "module": "./b.ts", "returns_schema": { "type": "float" }, "mock_return": 1, "other_mock_returns": [2, 1.0, 2.5] },
        "logic:c": { "kind": "logic", "module": "./c.ts" } } }"#;
    let loaded = load(&source(SCENE).with("ui/extensions.json", calls));
    let returns = |call: &str| loaded.project.extensions.calls[call].mock_returns();
    assert_eq!(returns("logic:a"), [false, true].map(Value::Bool));
    assert_eq!(returns("logic:b"), [1.0, 2.0, 2.5].map(Value::Float));
    assert_eq!(returns("logic:c"), []);
}

#[test]
fn extensions_need_matching_mocks() {
    let with = |calls: &str| {
        findings(&source(SCENE).with(
            "ui/extensions.json",
            format!("{{ \"calls\": {{ {calls} }} }}"),
        ))
    };
    let base = r#""kind": "ui", "module": "./NameInput.tsx""#;
    assert_only(
        &with(&format!(
            r#""ui:A": {{ {base}, "returns_schema": {{ "type": "int" }}, "mock_return": "x" }}"#
        )),
        "KRK-E002 ui/extensions.json:1:14 `ui:A` returns int, but its `mock_return` is string",
    );
    assert_only(
        &with(&format!(
            r#""ui:A": {{ {base}, "returns_schema": {{ "type": "int" }}, "mock_return": 1, "other_mock_returns": [2, "x"] }}"#
        )),
        "KRK-E002 ui/extensions.json:1:14 `ui:A` returns int, but one of its `other_mock_returns` is string",
    );
    assert_only(
        &with(&format!(
            r#""ui:A": {{ {base}, "returns_schema": {{ "type": "int" }} }}"#
        )),
        "KRK-E002 ui/extensions.json:1:14 `ui:A` returns a value, so it needs a `mock_return`",
    );
    assert_only(
        &with(&format!(r#""logic:A": {{ {base} }}"#)),
        "KRK-E001 ui/extensions.json:1:14 `logic:A` must start with `ui:`",
    );
    assert_only(
        &with(r#""ui:A": { "kind": "ui", "module": "./Gone.tsx" }"#),
        "KRK-W001 ui/extensions.json:1:14 no file for the module `ui:A`",
    );
}

#[test]
fn two_files_of_one_scene() {
    let found = findings(&source(SCENE).with(
        "scenes/other.scene.md",
        "---\nid: main\n---\n## start\n@ending x\n",
    ));
    assert_only(
        &found,
        "KRK-E001 scenes/other.scene.md:1:1 `scenes/main.scene.md` already defines the scene `main`",
    );
}

#[test]
fn a_bundle_loads_like_its_directory() {
    let source = source("## start\n**rin**: hi\n\n@ending done\n").with("world/lore.md", "secret");
    let bundle = ProjectBundle::new(&source).unwrap();
    assert!(!bundle.files.contains_key("world/lore.md"));
    let json = serde_json::to_string(&bundle).unwrap();
    let bundle: ProjectBundle = serde_json::from_str(&json).unwrap();
    let loaded = Project::load(&bundle).unwrap();
    assert_eq!(kuroko_project::check(&loaded).diagnostics, []);
    assert_eq!(loaded.project.asset_files().count(), 2);
}

/// "先輩" as GBK has it, which is what many editors in China save.
const GBK: &[u8] = b"---\nid: x\n---\n\xcf\xc8\xdd\x85\n";

#[test]
fn a_file_that_is_no_text_is_left_out_and_reported() {
    let root = std::env::temp_dir().join(format!("kuroko-gbk-{}", std::process::id()));
    let files = [
        "characters/x.yaml",
        "locales/ja.json",
        "scenes/x.scene.md",
        "theme.json",
        "ui/extensions.json",
        "world/x.md",
    ];
    let texts = [("kuroko.json", MANIFEST), ("scenes/main.scene.md", SCENE)];
    let texts = texts.map(|(path, text)| (path, text.as_bytes()));
    for (path, bytes) in texts.into_iter().chain(files.map(|path| (path, GBK))) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let source = kuroko_project::DirSource::new(&root).unwrap();
    let loaded = Project::load(&source);
    let bundle = ProjectBundle::new(&source);
    std::fs::write(root.join("kuroko.json"), GBK).unwrap();
    let broken = Project::load(&source);
    let unbundled = ProjectBundle::new(&source);
    std::fs::remove_dir_all(&root).unwrap();

    let loaded = loaded.unwrap();
    let mut found: Vec<_> = (loaded.diagnostics.iter())
        .filter(|found| found.message == "the file is not UTF-8 text")
        .map(|found| (found.file.as_str(), found.line))
        .collect();
    found.sort_unstable();
    assert_eq!(found, files.map(|file| (file, 4)));
    assert_eq!(loaded.project.scenes().count(), 1);
    // The player gets what can be read, and nothing without the manifest.
    let bundled = Project::load(&bundle.unwrap()).unwrap();
    assert_eq!(bundled.project.scenes().count(), 1);
    assert!(matches!(broken, Err(LoadError::Source(_))), "{broken:?}");
    unbundled.unwrap_err();
}

#[test]
fn directories_leave_generated_files_out() {
    let root = std::env::temp_dir().join(format!("kuroko-project-{}", std::process::id()));
    for (path, text) in [
        ("kuroko.json", MANIFEST),
        ("scenes/main.scene.md", SCENE),
        (".cache/x.json", ""),
        ("out/kuroko.json", ""),
        ("scenes/part/two.scene.md", SCENE),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let source = kuroko_project::DirSource::new(&root).unwrap();
    let files = source.files();
    let project = Project::load(&source).unwrap().project;
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        files,
        [
            "kuroko.json",
            "scenes/main.scene.md",
            "scenes/part/two.scene.md"
        ]
    );
    assert_eq!(
        project
            .scenes()
            .map(|scene| scene.id.as_str())
            .collect::<Vec<_>>(),
        ["main", "two"]
    );
}

#[test]
fn what_changed_turns_the_old_game_into_the_new_one() {
    let old = source(SCENE)
        .with("scenes/gone.scene.md", "---\nid: gone\n---\n")
        .with(
            "locales/ja.json",
            r#"{ "a": { "text": "あ" }, "b": { "text": "い" }, "c": 1 }"#,
        )
        .with_asset("assets/bg/old.png")
        .with_asset("assets/bg/same.png");
    let new = source("## start\nHi.\n\n@ending done\n")
        .with(
            "locales/ja.json",
            r#"{ "a": { "text": "ア" }, "b": { "text": "い" }, "d": 2 }"#,
        )
        .with_asset("assets/bg/new.png")
        .with_asset("assets/bg/same.png");
    let [old, new] = [&old, &new].map(|source| ProjectBundle::new(source).unwrap());
    let (over, removed) = new.since(&old);
    let changed: Vec<_> = over.files.keys().map(String::as_str).collect();
    assert_eq!(changed, ["locales/ja.json", "scenes/main.scene.md"]);
    assert_eq!(
        over.files["locales/ja.json"],
        r#"{"a":{"text":"ア"},"c":null,"d":2}"#
    );
    assert_eq!(over.assets, ["assets/bg/new.png"]);
    assert_eq!(removed, ["scenes/gone.scene.md", "assets/bg/old.png"]);

    let mut laid = old.clone();
    laid.lay(over.clone(), &removed);
    let json = |bundle: &ProjectBundle| -> serde_json::Value {
        serde_json::from_str(&bundle.files["locales/ja.json"]).unwrap()
    };
    assert_eq!(json(&laid), json(&new));
    laid.files.insert(
        "locales/ja.json".to_owned(),
        new.files["locales/ja.json"].clone(),
    );
    let mut assets = laid.assets.clone();
    assets.sort();
    assert_eq!((&laid.files, assets), (&new.files, new.assets.clone()));

    // Of two that change one file, what the other says stays.
    let mut both = old;
    let line = r#"{ "e": 3 }"#.to_owned();
    let extra = ProjectBundle {
        files: [("locales/ja.json".to_owned(), line)].into(),
        assets: Vec::new(),
        ..over.clone()
    };
    both.lay(extra, &[]);
    both.lay(over, &[]);
    assert_eq!(json(&both)["e"], 3);
    assert_eq!(json(&both)["d"], 2);
}
