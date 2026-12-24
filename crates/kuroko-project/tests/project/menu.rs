//! The words of the player's menus in each language, and those of a game.

use std::{collections::BTreeSet, fs, path::Path};

use indexmap::IndexMap;
use kuroko_project::{
    LoadedProject, MENU_LANGUAGES, MemorySource, MenuText, OptionText, Project, check, menu_words,
    menus_speak,
};

/// What a text has the player fill in.
fn filled(text: &str) -> BTreeSet<&str> {
    let parts = text.split("%{").skip(1);
    parts
        .map(|part| part.split_once('}').expect(text).0)
        .collect()
}

#[test]
fn every_language_has_all_words_of_the_menus() {
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/kuroko-player-ui/locales");
    let mut found = BTreeSet::new();
    let mut wrong = Vec::new();
    for file in fs::read_dir(folder).expect("the player's words") {
        let path = file.expect("a file").path();
        let language = path
            .file_stem()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(&path).expect("a text file");
        let words: IndexMap<String, String> = serde_json::from_str(&text).expect("JSON");
        for key in menu_words().keys().filter(|key| !words.contains_key(*key)) {
            wrong.push(format!("{language} lacks {key}"));
        }
        for (key, text) in &words {
            match menu_words().get(key) {
                None => wrong.push(format!("{language} has {key}, which nothing says")),
                Some(_) if text.trim().is_empty() => {
                    wrong.push(format!("{language}: {key} is empty"))
                }
                Some(now) if filled(now) != filled(text) => {
                    wrong.push(format!("{language}: {key} fills in other things: {text}"));
                }
                Some(_) => {}
            }
        }
        found.insert(language);
    }
    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(found, MENU_LANGUAGES.map(str::to_owned).into());
    assert!(menus_speak("zh-HK") && menus_speak("PT") && !menus_speak("he"));
}

fn load(default: &str, supported: &str, language: &str, file: &str) -> LoadedProject {
    let manifest = format!(
        r#"{{ "schema_version": 1, "id": "com.example.test", "title": "Test", "version": "1",
          "entry_scene": "main", "locales": {{ "default": "{default}", "supported": {supported} }} }}"#
    );
    let source = MemorySource::new()
        .with("kuroko.json", manifest)
        .with(
            "scenes/main.scene.md",
            "<!-- @id a -->\nDusk.\n\n@ending done \"Dawn\"\n",
        )
        .with(format!("locales/{language}.json"), file);
    Project::load(&source).expect("the project loads")
}

fn findings(loaded: &LoadedProject) -> Vec<String> {
    let found = check(loaded).diagnostics;
    let found = found
        .iter()
        .filter(|found| found.file.starts_with("locales/"));
    found
        .map(|found| match &found.help {
            Some(help) => format!("{}: {} ({help})", found.code, found.message),
            None => format!("{}: {}", found.code, found.message),
        })
        .collect()
}

#[test]
fn a_game_brings_words_for_a_language_the_menus_do_not_speak() {
    let menu = r#"{ "schema_version": 1, "language": "he",
      "menu": {
        "page.save": "שמירה",
        "page.loud": "טעינה",
        "gallery.count": { "source": "%{seen} / %{all}", "text": "%{seen} %{total}" },
        "ask.cancel": { "source": "Stop", "text": "ביטול" }
      },
      "titles": { "Test": "מבחן", "Dawn": "שחר" }, "beats": { "a": { "text": "דמדומים." } } }"#;
    let loaded = load("en", r#"["en", "he"]"#, "he", menu);
    let found = findings(&loaded).join("\n");
    for wanted in [
        "the menus have no words `page.loud` (did you mean `page.load`?)",
        "the player does not fill in `%{total}` there",
        "`gallery.count` leaves out `%{all}`",
        "`ask.cancel` was made from other words: it is now “Cancel”",
        "the menus do not speak `he`",
        "run `kuroko i18n extract --lang he --menu`",
    ] {
        assert!(found.contains(wanted), "{wanted}\n{found}");
    }

    let mut made = loaded.project.extract("he");
    // What is there is kept beside the English of today; the rest is only written when asked for.
    assert_eq!(
        made.menu.keys().collect::<Vec<_>>(),
        ["page.save", "gallery.count", "ask.cancel"]
    );
    assert_eq!(made.unused.menu["page.loud"].text(), "טעינה");
    let entry = |source: &str, text: &str, was: Option<&str>| {
        MenuText::Entry(OptionText {
            source: source.to_owned(),
            text: text.to_owned(),
            was: was.map(str::to_owned),
        })
    };
    assert_eq!(made.menu["page.save"], entry("Save", "שמירה", None));
    assert_eq!(
        made.menu["ask.cancel"],
        entry("Cancel", "ביטול", Some("Stop"))
    );
    let before = made.progress().missing;
    made.add_menu();
    assert_eq!(made.menu.len(), menu_words().len());
    assert_eq!(made.progress().missing, before + menu_words().len() - 3);
    assert_eq!(made.menu_words().count(), 3);
}

#[test]
fn the_language_of_the_scripts_has_words_for_the_menus_too() {
    let words =
        r#"{ "schema_version": 1, "language": "ja", "menu": { "title.start": "旅に出る" } }"#;
    let loaded = load("ja", r#"["ja"]"#, "ja", words);
    assert_eq!(findings(&loaded), Vec::<String>::new());
    let mut made = loaded.project.extract("ja");
    assert!(made.beats.is_empty() && made.titles.is_empty());
    // The menus speak Japanese: words the game leaves out are not missing.
    made.add_menu();
    assert_eq!(made.progress().missing, 0);

    let more = words.replace(r#""menu""#, r#""titles": { "Test": "試し" }, "menu""#);
    let found = findings(&load("ja", r#"["ja"]"#, "ja", &more)).join("\n");
    assert!(
        found.contains("only the `menu` of this file is read"),
        "{found}"
    );
}
