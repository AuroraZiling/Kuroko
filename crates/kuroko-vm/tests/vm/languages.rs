//! The story in other languages, and in two at once.

use std::sync::Arc;

use kuroko_project::{MemorySource, Project, Translation, Words};
use kuroko_vm::{
    AudioCommand, Beat, PersistentStore, PlaytestRunner, SaveInfo, Story, TextMarkKind, TextRun, Vm,
};
use serde_json::json;

use crate::{RICH, go_on, story_of, text};

const MANIFEST: &str = r#"{ "schema_version": 1, "id": "com.example.lamps", "title": "Two Lamps",
  "version": "1", "entry_scene": "main",
  "variables": { "name": { "type": "string", "default": "Yuma" }, "love": { "type": "int", "default": 2 } },
  "locales": { "default": "en", "supported": ["en", "ja", "fr"] } }"#;

const SCENE: &str = r#"---
title: Dusk
---
## start | The Hill
@voice rin/hello
<!-- @id a -->
**Rin**: Hello, {{name}}. {do: @se bell}Look{w=0.5}, {do: @camera shake=0.5(0.3s)}there.{nw}

<!-- @id b -->
@choice
- Stay [disabled_if: love > 1, hint: "Not yet"] -> @jump #start
- Go -> @set name = "Sora"

@mode nvl
<!-- @id c -->
It is late, {{name}}.

<!-- @id d -->
**Rin** (voice=rin/bye): Good night.

@ending dawn "Dawn"
"#;

fn source(edit: &dyn Fn(&mut Translation)) -> MemorySource {
    let source = MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with(
            "theme.json",
            r#"{ "hud": { "enabled": true, "items": [{ "label": "Love", "expr": "love" }] } }"#,
        )
        .with("characters/rin.yaml", "id: rin\nname: Rin\n")
        .with("scenes/main.scene.md", SCENE)
        .with_asset("assets/audio/voice/rin/hello.ogg")
        .with_asset("assets/audio/voice/rin/bye.ogg")
        .with_asset("assets/audio/voice/ja/hello.ogg")
        .with_asset("assets/audio/voice/ja/late.ogg");
    let project = Project::load(&source).expect("the project loads").project;
    let mut japanese = project.extract("ja");
    let word = |words: &mut Words, text: &str, made: &str| {
        *words.get_mut(text).expect("it is extracted") = made.to_owned();
    };
    word(&mut japanese.names, "Rin", "凛");
    word(&mut japanese.titles, "Dawn", "夜明け");
    word(&mut japanese.titles, "Two Lamps", "二つの灯");
    word(&mut japanese.hud, "Love", "好感度");
    word(&mut japanese.hints, "Not yet", "まだ");
    let mut say = |id: &str, text: &str, voice: &str| {
        let beat = &mut japanese.beats[id];
        beat.text = Some(text.to_owned());
        beat.voice = Some(voice.to_owned());
    };
    say(
        "a",
        "ほら{w=1}、{do: @se bell}見て。こんばんは、{{name}}。",
        "ja/hello",
    );
    say("c", "もう遅いよ、{{name}}。", "ja/late");
    japanese.beats["b"].options[1].text = "行く".to_owned();
    edit(&mut japanese);
    let mut french = project.extract("fr");
    french.beats["a"].text = Some("Bonsoir {{name}}.".to_owned());
    let json = |translation: &Translation| {
        serde_json::to_string(translation).expect("a translation has a JSON form")
    };
    source
        .with("locales/ja.json", json(&japanese))
        .with("locales/fr.json", json(&french))
}

fn vm(language: Option<&str>, subtitles: Option<&str>) -> Vm {
    let mut profile = PersistentStore::default();
    profile.preferences.language = language.map(str::to_owned);
    profile.preferences.subtitles = subtitles.map(str::to_owned);
    Vm::new(story_of(&source(&|_| {})), profile)
}

fn plain(runs: &[TextRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}

fn subtitle(vm: &Vm) -> Option<String> {
    match &vm.view().beat {
        Beat::Line(line) => line.subtitle.as_deref().map(plain),
        beat => panic!("expected a line, found {beat:?}"),
    }
}

fn voices(audio: impl IntoIterator<Item = AudioCommand>) -> Vec<String> {
    let path = |command| match command {
        AudioCommand::PlayVoice { path, .. } => path,
        _ => None,
    };
    audio.into_iter().filter_map(path).collect()
}

#[test]
fn a_story_is_told_in_the_players_language() {
    let mut vm = vm(Some("ja"), None);
    assert_eq!(vm.title("Two Lamps"), "二つの灯");
    let start = vm.start().unwrap();
    assert_eq!(text(&vm), "ほら、見て。こんばんは、Yuma。");
    assert_eq!(subtitle(&vm), None);
    let audio = start.frames.into_iter().flat_map(|frame| frame.audio);
    assert_eq!(voices(audio), ["assets/audio/voice/ja/hello.ogg"]);
    let Beat::Line(line) = &vm.view().beat else {
        panic!("a line")
    };
    assert_eq!(line.speaker.as_ref().unwrap().name, "凛");
    assert_eq!(
        line.voice.as_ref().unwrap().path.as_deref(),
        Some("assets/audio/voice/ja/hello.ogg")
    );
    // The pause is the translation's, the staging the script's: its second cue
    // has no place in the translation and keeps its own.
    let marks: Vec<_> = line.marks.iter().map(|mark| (mark.at, mark.kind)).collect();
    assert_eq!(
        marks,
        [
            (2, TextMarkKind::Pause { ms: Some(1000) }),
            (3, TextMarkKind::Cue),
            (12, TextMarkKind::Cue)
        ]
    );
    assert_eq!(line.cues.len(), 2);
    assert!(line.auto_advance);
    let hud = vm.view().hud.as_ref().unwrap();
    assert_eq!(hud[0].label, "好感度");

    let choice = vm.step_advance().unwrap().view.beat;
    let Beat::Choice(choice) = choice else {
        panic!("a choice")
    };
    let prompt = choice.prompt.unwrap();
    assert_eq!(plain(&prompt.runs), "ほら、見て。こんばんは、Yuma。");
    assert_eq!(prompt.origin, None);
    // What is not translated stays in the words of the script.
    let options: Vec<_> = choice.options.iter().map(|o| plain(&o.runs)).collect();
    assert_eq!(options, ["Stay", "行く"]);
    assert_eq!(choice.options[0].hint.as_deref(), Some("まだ"));

    // A line can have a voice in one language only.
    let late = vm.choose(1).unwrap();
    let audio = late.frames.into_iter().flat_map(|frame| frame.audio);
    assert_eq!(voices(audio), ["assets/audio/voice/ja/late.ogg"]);
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "Good night.");
    let page: Vec<_> = vm
        .view()
        .page
        .iter()
        .map(|line| plain(&line.runs))
        .collect();
    assert_eq!(page, ["もう遅いよ、Sora。", "Good night."]);
    let lines = vm.backlog();
    let lines: Vec<_> = lines.iter().map(|line| plain(&line.runs)).collect();
    assert_eq!(
        lines,
        [
            "ほら、見て。こんばんは、Yuma。",
            "もう遅いよ、Sora。",
            "Good night."
        ]
    );
    vm.step_advance().unwrap();
    let ending = vm.ending().unwrap();
    assert_eq!(ending.ending.as_deref(), Some("dawn"));
    assert_eq!(ending.title.as_deref(), Some("夜明け"));
}

#[test]
fn two_languages_are_shown_at_once() {
    let mut both = vm(Some("ja"), Some("en"));
    both.start().unwrap();
    assert_eq!(
        subtitle(&both).as_deref(),
        Some("Hello, Yuma. Look, there.")
    );
    both.step_advance().unwrap();
    let Beat::Choice(choice) = &both.view().beat else {
        panic!("a choice")
    };
    let prompt = choice.prompt.as_ref().unwrap();
    assert_eq!(
        prompt.subtitle.as_deref().map(plain).as_deref(),
        Some("Hello, Yuma. Look, there.")
    );
    // The same words are not shown twice.
    let second: Vec<_> = choice
        .options
        .iter()
        .map(|o| o.subtitle.is_some())
        .collect();
    assert_eq!(second, [false, true]);
    both.choose(1).unwrap();
    assert_eq!(
        both.view().page[0]
            .subtitle
            .as_deref()
            .map(plain)
            .as_deref(),
        Some("It is late, Sora.")
    );
    let log = both.backlog();
    assert_eq!(
        log[1].subtitle.as_deref().map(plain).as_deref(),
        Some("It is late, Sora.")
    );

    let mut script = vm(None, Some("fr"));
    script.start().unwrap();
    assert_eq!(text(&script), "Hello, Yuma. Look, there.");
    assert_eq!(subtitle(&script).as_deref(), Some("Bonsoir Yuma."));
    // The voice goes with the language that is read.
    let spoken = script.backlog()[0].voice.clone().unwrap();
    assert_eq!(spoken.key, "rin/hello");

    // Neither the same language twice nor one the game does not have.
    for (first, second) in [
        (Some("ja"), Some("ja")),
        (Some("en"), Some("en")),
        (None, Some("en")),
        (Some("de"), Some("de")),
    ] {
        let mut one = vm(first, second);
        one.start().unwrap();
        assert_eq!(subtitle(&one), None, "{first:?} {second:?}");
    }
}

#[test]
fn the_language_changes_in_the_middle_of_the_story() {
    let mut vm = vm(None, None);
    vm.start().unwrap();
    vm.step_advance().unwrap();
    vm.choose(1).unwrap();
    vm.step_advance().unwrap();
    let before = vm.view().clone();
    let state = (vm.snapshot(), vm.anchor(), vm.decisions().to_vec());
    let page = |vm: &Vm| -> Vec<String> {
        let lines = vm.view().page.iter();
        lines.map(|line| plain(&line.runs)).collect()
    };
    assert_eq!(page(&vm), ["It is late, Sora.", "Good night."]);

    vm.persistent_mut().preferences.language = Some("ja".to_owned());
    vm.retell();
    assert_eq!(page(&vm), ["もう遅いよ、Sora。", "Good night."]);
    // The story did not move, and a save says what the player read.
    assert_eq!((vm.snapshot(), vm.anchor(), vm.decisions().to_vec()), state);
    vm.rollback(1).unwrap();
    assert_eq!(text(&vm), "もう遅いよ、Sora。");
    let slot = vm.save(SaveInfo::default()).unwrap();
    assert_eq!(slot.summary, "もう遅いよ、Sora。");
    assert_eq!(slot.scene_title, "Dusk");

    // It is loaded in whatever language is read then.
    let text_of = serde_json::to_string(&slot).unwrap();
    vm.persistent_mut().preferences.language = None;
    vm.load(&serde_json::from_str(&text_of).unwrap()).unwrap();
    assert_eq!(page(&vm), ["It is late, Sora."]);
    vm.step_advance().unwrap();
    assert_eq!(vm.view().page, before.page);
}

#[test]
fn a_story_goes_the_same_way_in_every_language() {
    // A translation that cannot be read is left out.
    let source = source(&|japanese| {
        japanese.beats["c"].text = Some("{shake}もう".to_owned());
    });
    let story = Arc::new(Story::new(Project::load(&source).unwrap().project));
    let mut profile = PersistentStore::default();
    profile.preferences.language = Some("ja".to_owned());
    let mut japanese = Vm::new(Arc::clone(&story), profile);
    let mut english = Vm::new(Arc::clone(&story), PersistentStore::default());
    for step in 0..5 {
        go_on(&mut japanese, step).unwrap();
        go_on(&mut english, step).unwrap();
        assert_eq!(japanese.anchor(), english.anchor());
        assert_eq!(japanese.snapshot(), english.snapshot());
        assert_eq!(japanese.vars(), english.vars());
        if step == 2 {
            assert_eq!(text(&japanese), text(&english));
        }
    }
    assert!(PlaytestRunner::new(story).sweep().passed());
}

#[test]
fn clips_are_loaded_in_the_players_language() {
    let clips = |vm: &Vm| -> Vec<String> {
        let paths = vm.upcoming_assets().into_iter();
        paths
            .filter_map(|path| Some(path.strip_prefix("assets/audio/voice/")?.to_owned()))
            .collect()
    };
    assert_eq!(clips(&vm(None, None)), ["rin/hello.ogg", "rin/bye.ogg"]);
    assert_eq!(
        clips(&vm(Some("ja"), None)),
        ["ja/hello.ogg", "ja/late.ogg", "rin/bye.ogg"]
    );
}

#[test]
fn a_story_without_translations_remembers_no_origins() {
    let mut vm = crate::vm(RICH);
    for step in 0..8 {
        go_on(&mut vm, step).unwrap();
    }
    let slot = vm.save(SaveInfo::default()).unwrap();
    assert!(!serde_json::to_string(&slot).unwrap().contains("origin"));
}

#[test]
fn screens_get_records_in_the_language_of_the_player() {
    let calls = r#"{ "calls": { "ui:Map": { "kind": "ui", "module": "./Map.tsx", "collections": {
        "places": { "fields": {
            "name": { "type": "string", "localized": true },
            "hint": { "type": "string", "localized": true, "optional": true },
            "far": { "type": "int" },
            "picture": { "type": "asset", "kind": "bg", "optional": true },
            "views": { "type": "list", "items": { "type": "asset", "kind": "bg" }, "optional": true }
        } } } } } }"#;
    let source = MemorySource::new()
        .with("kuroko.json", MANIFEST)
        .with("scenes/main.scene.md", "## start\nHello.\n")
        .with("ui/extensions.json", calls)
        .with(
            "data/places/mill.yaml",
            "id: mill\norder: 2\nname: The mill\nhint: It turns\nfar: 3\npicture: mill\n",
        )
        .with(
            "data/places/hill.yaml",
            "id: hill\norder: 1\nname: The hill\nfar: 1\nviews: [mill, dusk]\n",
        )
        .with_asset("assets/bg/mill.png")
        .with(
            "locales/ja.json",
            r#"{ "schema_version": 1, "language": "ja", "records": {
                "places/mill/name": { "source": "The mill", "text": "水車小屋" },
                "places/mill/hint": { "source": "It turns", "text": "" } } }"#,
        );
    let story = story_of(&source);
    let vm = Vm::new(Arc::clone(&story), PersistentStore::default());
    let mill = json!({ "key": "mill", "file": "assets/bg/mill.png" });
    let hill = json!({ "id": "hill", "name": "The hill", "far": 1,
        "views": [mill, { "key": "dusk", "file": null }] });
    let own =
        json!({ "id": "mill", "name": "The mill", "hint": "It turns", "far": 3, "picture": mill });
    assert_eq!(json!(vm.records("places")), json!([hill, own]));
    let mut japanese = PersistentStore::default();
    japanese.preferences.language = Some("ja".to_owned());
    let vm = Vm::new(story, japanese);
    let mut made = own;
    made["name"] = json!("水車小屋");
    assert_eq!(json!(vm.records("places")), json!([hill, made]));
    assert!(vm.records("people").is_empty());
}
