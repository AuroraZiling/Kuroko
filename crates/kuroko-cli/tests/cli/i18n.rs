use std::fs;

use serde_json::Value;

use crate::{kuroko, starter};

const FILE: &str = "game/locales/ja.json";

#[test]
fn a_game_is_translated_step_by_step() {
    let dir = starter();
    let extract = |arguments: &[&str]| {
        let command = [&["i18n", "extract", "game", "--json"], arguments].concat();
        kuroko(dir.path(), &command)
    };
    // The starter has one language, and beats without ids.
    let none = extract(&[]);
    assert_eq!(none.code, 2, "{}", none.stdout);
    for wrong in ["en", "Japanese"] {
        assert_eq!(extract(&["--lang", wrong]).code, 2, "{wrong}");
    }
    let early = extract(&["--lang", "ja"]);
    assert_eq!(early.code, 1);
    assert_eq!(early.json()["unfrozen"].as_array().map(Vec::len), Some(2));
    assert!(!dir.path().join(FILE).exists());

    kuroko(dir.path(), &["freeze-ids", "game"]);
    let first = extract(&["--lang", "ja"]);
    assert_eq!(first.code, 0, "{}", first.stdout);
    let report = first.json();
    let file = &report["files"][0];
    assert_eq!(file["file"], "locales/ja.json");
    assert_eq!(
        (&file["changed"], &file["offered"]),
        (&true.into(), &false.into())
    );
    assert_eq!(
        (&file["translated"], &file["missing"]),
        (&0.into(), &file["texts"])
    );

    // Offered in the manifest, it needs no naming, and nothing is lost.
    let manifest = dir.path().join("game/kuroko.json");
    let text = fs::read_to_string(&manifest).expect("the manifest");
    let mut json: Value = serde_json::from_str(&text).expect("it is JSON");
    json["locales"]["supported"] = serde_json::json!(["en", "ja"]);
    fs::write(&manifest, json.to_string()).expect("the manifest can be written");
    let path = dir.path().join(FILE);
    let text = fs::read_to_string(&path).expect("the translation");
    let made = text.replacen("\"text\": \"\"", "\"text\": \"夕暮れ\"", 1);
    fs::write(&path, made.replace('\n', "\r\n")).expect("it can be written");
    let again = extract(&[]).json();
    let file = &again["files"][0];
    assert_eq!(
        (&file["changed"], &file["offered"]),
        (&false.into(), &true.into())
    );
    assert_eq!(file["translated"], 1);

    let check = kuroko(dir.path(), &["check", "game", "--json"]);
    assert_eq!(check.code, 0, "{}", check.stdout);
    let found = check.json();
    let found = found["diagnostics"].as_array().expect("a list");
    let codes: Vec<_> = found.iter().map(|found| &found["code"]).collect();
    assert!(codes.contains(&&"KRK-W005".into()), "{codes:?}");
}

#[test]
fn the_words_of_the_menus_are_extracted_when_asked_for() {
    let dir = starter();
    // In the language of the scripts there is nothing else, and nothing needs an id.
    let own = ["i18n", "extract", "game", "--menu", "--json"];
    let own = kuroko(dir.path(), &own);
    assert_eq!(own.code, 0, "{}", own.stdout);
    assert_eq!(own.json()["files"][0]["file"], "locales/en.json");
    assert_eq!(own.json()["files"][0]["missing"], 0);
    let check = kuroko(dir.path(), &["check", "game", "--json"]).stdout;
    assert!(!check.contains("KRK-W005"), "{check}");

    kuroko(dir.path(), &["freeze-ids", "game"]);
    let he = [
        "i18n", "extract", "game", "--lang", "he", "--menu", "--json",
    ];
    assert_eq!(kuroko(dir.path(), &he).code, 0);
    let text = fs::read_to_string(dir.path().join("game/locales/he.json")).expect("the file");
    let made: Value = serde_json::from_str(&text).expect("it is JSON");
    assert_eq!(made["menu"]["page.save"]["source"], "Save");
    assert_eq!(made["language"], "he");
}

#[test]
fn a_damaged_translation_is_not_written_over() {
    let dir = starter();
    kuroko(dir.path(), &["freeze-ids", "game"]);
    let path = dir.path().join(FILE);
    fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    for damaged in [
        "{ \"language\": ",
        r#"{ "schema_version": 1, "language": "fr" }"#,
    ] {
        fs::write(&path, damaged).expect("the file can be written");
        let run = kuroko(
            dir.path(),
            &["i18n", "extract", "game", "--lang", "ja", "--json"],
        );
        assert_eq!(run.code, 1, "{}", run.stdout);
        assert_eq!(run.json()["diagnostics"][0]["file"], "locales/ja.json");
        assert_eq!(fs::read_to_string(&path).expect("the file"), damaged);
    }
}
