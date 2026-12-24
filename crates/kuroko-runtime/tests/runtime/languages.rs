//! The player in other languages.

use kuroko_project::{MemorySource, Project, ProjectBundle};
use kuroko_runtime::{Game, Player};
use kuroko_vm::{Beat, TextRun};

const MANIFEST: &str = r#"{ "schema_version": 1, "id": "com.example.tea", "title": "Tea",
  "version": "1", "entry_scene": "main",
  "locales": { "default": "en", "supported": ["en", "zh-CN", "fr"] } }"#;
const SCENE: &str = "---\ntitle: The Shop\n---\n## start | Dusk\n<!-- @id a -->\n**Ren** (voice=sugar): Sugar?{do: @se bell}\n\n<!-- @id b -->\nRain.\n\n@ending end \"Sweet\"\n";

/// A game that has Chinese beside English, and offers a French it lacks.
fn player() -> Player {
    let source = MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("scenes/main.scene.md", SCENE)
        .with("characters/ren.yaml", "id: ren\nname: Ren\n")
        .with_asset("assets/audio/voice/sugar.ogg")
        .with_asset("assets/audio/voice/zh/sugar.ogg");
    let project = Project::load(&source).unwrap().project;
    let mut chinese = project.extract("zh-CN");
    for (text, made) in [
        ("Tea", "茶"),
        ("The Shop", "茶馆"),
        ("Dusk", "黄昏"),
        ("Sweet", "甜"),
    ] {
        chinese.titles.insert(text.to_owned(), made.to_owned());
    }
    chinese.names.insert("Ren".to_owned(), "莲".to_owned());
    chinese.beats["a"].text = Some("要糖吗？".to_owned());
    chinese.beats["a"].voice = Some("zh/sugar".to_owned());
    chinese.beats["b"].text = Some("下雨了。".to_owned());
    let source = source.with(
        "locales/zh-CN.json",
        serde_json::to_string(&chinese).unwrap(),
    );
    // As the web has it: from the text of a bundle.
    let bundle = serde_json::to_string(&ProjectBundle::new(&source).unwrap()).unwrap();
    Player::new(Game::from_bundle(&bundle).unwrap())
}

pub(crate) fn plain(runs: &[TextRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

fn line(beat: &Beat) -> (String, Option<String>) {
    match beat {
        Beat::Line(line) => (plain(&line.runs), line.subtitle.as_deref().map(plain)),
        beat => panic!("expected a line, found {beat:?}"),
    }
}

#[test]
fn a_new_player_is_met_in_their_language() {
    let mut player = player();
    let info = player.info();
    let languages = info.languages.iter();
    let languages: Vec<_> = languages
        .map(|l| (l.tag.as_str(), l.name.as_str()))
        .collect();
    assert_eq!(languages, [("en", "English"), ("zh-CN", "简体中文")]);
    assert_eq!((info.language.as_str(), info.title.as_str()), ("en", "Tea"));

    player.greet(&["de-DE".to_owned()]);
    assert_eq!(player.preferences().language, None);
    player.greet(&["zh-Hans-CN".to_owned(), "en".to_owned()]);
    let info = player.info();
    assert_eq!(
        (info.language.as_str(), info.title.as_str()),
        ("zh-CN", "茶")
    );
    assert_eq!(
        (info.locale.as_str(), info.cast[0].name.as_str()),
        ("en", "莲")
    );
    // The choice is theirs from then on.
    player.greet(&["en".to_owned()]);
    assert_eq!(player.info().language, "zh-CN");
    let profile = player.take_profile().unwrap();
    assert!(profile.contains(r#""language":"zh-CN""#));
}

#[test]
fn the_story_changes_its_language_where_it_stands() {
    let mut player = player();
    player.start().unwrap();
    assert_eq!(line(&player.view().beat), ("Sugar?".to_owned(), None));
    let mut settings = player.preferences().clone();
    settings.language = Some("zh-CN".to_owned());
    settings.subtitles = Some("en".to_owned());
    player.set_preferences(settings);

    let both = ("要糖吗？".to_owned(), Some("Sugar?".to_owned()));
    let view = player.view();
    assert_eq!(line(&view.beat), both);
    let Beat::Line(beat) = &view.beat else {
        panic!("a line")
    };
    assert!(beat.cues.is_empty(), "they come from `next_cue`");
    assert_eq!(plain(&player.backlog()[0].runs), "要糖吗？");
    assert!(player.next_cue().is_some());

    let saved = player.save(7).unwrap();
    let info = player.save_info("1", saved);
    assert_eq!(
        (
            info.scene_title.as_str(),
            info.label_title.as_deref(),
            info.summary.as_str()
        ),
        ("茶馆", Some("黄昏"), "要糖吗？")
    );
    player.advance().unwrap();
    player.advance().unwrap();
    assert_eq!(player.gallery().endings[0].title.as_deref(), Some("甜"));
}

#[test]
fn the_files_of_the_players_language_come_first() {
    let mut player = player();
    assert_eq!(player.upcoming(), ["assets/audio/voice/sugar.ogg"]);
    player.greet(&["zh".to_owned()]);
    assert_eq!(player.upcoming(), ["assets/audio/voice/zh/sugar.ogg"]);
}
