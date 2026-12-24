//! `locales/*.json`: extracting, merging and checking translations.

use kuroko_project::{LoadedProject, MemorySource, Project, Translation, check, language_name};

const MANIFEST: &str = r#"{ "schema_version": 1, "id": "com.example.test", "title": "Two Lamps",
  "version": "1", "entry_scene": "main",
  "variables": { "name": { "type": "string", "default": "Yuma" } },
  "locales": { "default": "en", "supported": ["en", "ja"] } }"#;

const SCENE: &str = "---
id: main
title: Dusk
---

## start | The Hill

<!-- @id main_001 -->
The light {shake}goes{/shake}.<!-- a note -->

@voice hello

<!-- @id main_002 -->
**Rin**: Hello, {{name}}.

<!-- @id main_003 -->
@choice
- Stay [disabled_if: name == \"Yuma\", hint: \"Not you\"] -> @jump #start
- Go -> @jump #start

<!-- @id main_004 -->
**Old Man** as \"Stranger\": Well.

@ending done \"Dawn\"
";

fn source(scene: &str, translation: Option<&str>) -> MemorySource {
    let source = MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("characters/rin.yaml", "id: rin\nname: Rin\n")
        .with("scenes/main.scene.md", scene)
        .with_asset("assets/audio/voice/hello.ogg");
    match translation {
        Some(text) => source.with("locales/ja.json", text),
        None => source,
    }
}

fn load(scene: &str, translation: Option<&str>) -> LoadedProject {
    Project::load(&source(scene, translation)).expect("the project loads")
}

fn json(translation: &Translation) -> String {
    serde_json::to_string_pretty(translation).expect("a translation has a JSON form")
}

/// What is said about the translations.
fn findings(loaded: &LoadedProject) -> Vec<String> {
    let found = check(loaded).diagnostics;
    let found = found
        .iter()
        .filter(|found| found.file.starts_with("locales") || found.code.as_str() == "KRK-W005");
    found
        .map(|found| format!("{} {}", found.code, found.message))
        .collect()
}

#[test]
fn the_gallery_and_the_music_have_titles() {
    let manifest = crate::MANIFEST.replace(
        "\"persistent_variables\"",
        r#""gallery": { "groups": [{ "title": "A kiss", "cgs": ["kiss"] }] },
  "music": { "theme": { "title": "Main theme", "composer": "Someone" } },
  "persistent_variables""#,
    );
    let game = crate::source("## start\nHi.\n@ending done\n").with("kuroko.json", manifest);
    let extracted = crate::load(&game).project.extract("ja");
    let titles: Vec<_> = extracted.titles.keys().map(String::as_str).collect();
    assert_eq!(titles, ["A kiss", "Main theme", "Test"]);
}

#[test]
fn everything_players_read_is_extracted_in_order() {
    let loaded = load(SCENE, None);
    let extracted = loaded.project.extract("ja");
    let expected = r#"{
  "schema_version": 1,
  "language": "ja",
  "names": {
    "Rin": "",
    "Stranger": ""
  },
  "titles": {
    "Dawn": "",
    "Dusk": "",
    "The Hill": "",
    "Two Lamps": ""
  },
  "hud": {},
  "hints": {
    "Not you": ""
  },
  "beats": {
    "main_001": {
      "source": "The light {shake}goes{/shake}.",
      "text": ""
    },
    "main_002": {
      "speaker": "Rin",
      "source": "Hello, {{name}}.",
      "text": "",
      "voice": ""
    },
    "main_003": {
      "options": [
        {
          "source": "Stay",
          "text": ""
        },
        {
          "source": "Go",
          "text": ""
        }
      ]
    },
    "main_004": {
      "speaker": "Old Man",
      "source": "Well.",
      "text": ""
    }
  }
}"#;
    assert_eq!(json(&extracted), expected);
    let progress = extracted.progress();
    assert_eq!((progress.texts, progress.missing), (12, 12));
    assert_eq!(
        findings(&loaded),
        ["KRK-W005 `ja` is offered, but there is no `locales/ja.json`"]
    );
}

/// The extracted translation with `edits` made to its text.
fn translated(scene: &str, edits: &[(&str, &str)]) -> String {
    let mut text = json(&load(scene, None).project.extract("ja"));
    for (from, to) in edits {
        assert!(text.contains(from), "{from} is not in {text}");
        text = text.replacen(from, to, 1);
    }
    text
}

#[test]
fn translations_stay_while_the_script_changes() {
    let made = translated(
        SCENE,
        &[
            ("\"Rin\": \"\"", "\"Rin\": \"凛\""),
            (
                "goes{/shake}.\",\n      \"text\": \"\"",
                "goes{/shake}.\",\n      \"text\": \"{shake}消える{/shake}。\"",
            ),
            (
                "\"Stay\",\n          \"text\": \"\"",
                "\"Stay\",\n          \"text\": \"残る\"",
            ),
            (
                "\"Go\",\n          \"text\": \"\"",
                "\"Go\",\n          \"text\": \"行く\"",
            ),
            (
                "\"Well.\",\n      \"text\": \"\"",
                "\"Well.\",\n      \"text\": \"さて。\"",
            ),
        ],
    );
    // One line changes, the options change places and get another between
    // them, and a line goes.
    let edited = SCENE
        .replace("goes{/shake}", "leaves{/shake}")
        .replace("- Go -> @jump #start\n", "")
        .replace(
            "- Stay ",
            "- Go -> @jump #start\n- Wait -> @jump #start\n- Stay ",
        )
        .replace(
            "<!-- @id main_004 -->\n**Old Man** as \"Stranger\": Well.\n",
            "",
        );
    let loaded = load(&edited, Some(&made));
    let extracted = loaded.project.extract("ja");
    assert_eq!(extracted.names["Rin"], "凛");
    let line = &extracted.beats["main_001"];
    assert_eq!(
        line.source.as_deref(),
        Some("The light {shake}leaves{/shake}.")
    );
    assert_eq!(line.text.as_deref(), Some("{shake}消える{/shake}。"));
    assert_eq!(line.was.as_deref(), Some("The light {shake}goes{/shake}."));
    let options: Vec<_> = extracted.beats["main_003"]
        .options
        .iter()
        .map(|option| {
            (
                option.source.as_str(),
                option.text.as_str(),
                option.was.is_some(),
            )
        })
        .collect();
    assert_eq!(
        options,
        [
            ("Go", "行く", false),
            ("Wait", "", false),
            ("Stay", "残る", false)
        ]
    );
    assert_eq!(
        extracted.unused.beats["main_004"].text.as_deref(),
        Some("さて。")
    );
    assert_eq!(extracted.unused.len(), 1);
    let progress = extracted.progress();
    assert_eq!((progress.missing, progress.outdated), (7, 1));

    // Extracting again changes nothing, and what comes back is translated.
    let again = load(&edited, Some(&json(&extracted)));
    assert_eq!(again.project.extract("ja"), extracted);
    let back = load(SCENE, Some(&json(&extracted))).project.extract("ja");
    assert!(back.unused.is_empty());
    assert_eq!(back.beats["main_004"].text.as_deref(), Some("さて。"));
    assert_eq!(back.beats["main_001"].was, None);
    assert_eq!(json(&back), made);
}

#[test]
fn what_a_translation_lacks_is_reported() {
    let made = translated(
        SCENE,
        &[
            (
                "Hello, {{name}}.\",\n      \"text\": \"\",\n      \"voice\": \"\"",
                "Hello.\",\n      \"text\": \"やあ\",\n      \"voice\": \"ja/hello\"",
            ),
            (
                "goes{/shake}.\",\n      \"text\": \"\"",
                "goes{/shake}.\",\n      \"text\": \"{shake}消える\"",
            ),
            (
                "\"Well.\",\n      \"text\": \"\"",
                "\"Well.\",\n      \"text\": \"{{who}}\"",
            ),
        ],
    );
    let loaded = load(SCENE, Some(&made));
    let mut found = findings(&loaded);
    found.sort();
    assert_eq!(
        found,
        [
            "KRK-E001 in `main_001`: `{shake}` is never closed with `{/shake}`",
            "KRK-E002 in `main_004`: undeclared variable `who`",
            "KRK-W001 no file for the voice `ja/hello`; a placeholder stands in",
            "KRK-W005 9 of 12 texts are not translated: players read the script's words there",
            "KRK-W005 `main_002` leaves out `{{name}}`",
            "KRK-W005 `main_002` was translated from other words: it is now “Hello, {{name}}.”",
        ]
    );
}

#[test]
fn lines_without_an_id_cannot_be_translated() {
    let scene = SCENE.replace("<!-- @id main_002 -->\n", "");
    let made = json(&load(&scene, None).project.extract("ja"));
    let loaded = load(&scene, Some(&made));
    let unfrozen: Vec<_> = loaded.project.unfrozen_texts().into_iter().collect();
    assert_eq!(unfrozen, [("scenes/main.scene.md", 1)]);
    assert!(
        findings(&loaded)
            .contains(&"KRK-W005 a text here has no id, so it cannot be translated".to_owned())
    );
}

#[test]
fn players_choose_among_the_languages_that_are_there() {
    let loaded = load(SCENE, None);
    assert_eq!(loaded.project.languages(), ["en"]);
    let made = json(&loaded.project.extract("ja"));
    assert_eq!(load(SCENE, Some(&made)).project.languages(), ["en", "ja"]);
    // A file by another name is not the language's.
    let source = source(SCENE, None).with("locales/fr.json", &made);
    let loaded = Project::load(&source).expect("the project loads");
    assert!(loaded.diagnostics[0].message.contains("`ja.json`"));
    assert_eq!(loaded.project.languages(), ["en"]);

    assert_eq!(language_name("zh-CN"), "简体中文");
    assert_eq!(language_name("fr-CA"), "Français (CA)");
    assert_eq!(language_name("tlh"), "tlh");
}
