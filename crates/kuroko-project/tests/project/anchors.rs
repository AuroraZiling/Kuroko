use std::collections::BTreeSet;

use kuroko_project::{BeatAnchor, BeatKind, MatchLevel, Project, freeze_ids};
use kuroko_script::{Shorthands, parse_scene};

use crate::{load, source};

const SCENE: &str = "## start\nThe roof is empty.\n\n**Rin**: You came.\n\n**Rin**: I waited for you.\n\n**Rin**: ……\n\n@ending done\n";

fn project(scene: &str) -> Project {
    load(&source(scene)).project
}

fn anchor(scene: &str, ordinal: usize) -> BeatAnchor {
    project(scene)
        .scene("main")
        .unwrap()
        .anchor("start", ordinal)
        .unwrap()
}

/// Where the anchor of the beat `ordinal` of `SCENE` is found in `edited`.
fn found(ordinal: usize, edited: &str) -> (Option<usize>, MatchLevel) {
    let found = project(edited).find_beat(&anchor(SCENE, ordinal)).unwrap();
    (found.ordinal, found.level)
}

#[test]
fn unchanged_scripts_match_by_text() {
    for ordinal in 0..4 {
        assert_eq!(
            found(ordinal, SCENE),
            (Some(ordinal), MatchLevel::Fingerprint)
        );
    }
}

#[test]
fn text_survives_inserting_three_beats_earlier() {
    let edited = SCENE.replace(
        "The roof is empty.\n",
        "One.\n\n**Rin**: Two.\n\n@wait 1s\nThe roof is empty.\n",
    );
    for ordinal in 0..4 {
        assert_eq!(
            found(ordinal, &edited),
            (Some(ordinal + 3), MatchLevel::Fingerprint)
        );
    }
}

#[test]
fn position_survives_fixing_a_typo_in_place() {
    let edited = SCENE.replace("I waited for you.", "I have waited for you.");
    assert_eq!(found(2, &edited), (Some(2), MatchLevel::Ordinal));
}

#[test]
fn punctuation_tags_and_case_do_not_change_the_text() {
    let edited = SCENE.replace("I waited for you.", "I {shake}waited{/shake}{w} for   YOU!");
    assert_eq!(found(2, &edited), (Some(2), MatchLevel::Fingerprint));
}

#[test]
fn frozen_ids_survive_everything() {
    let frozen = freeze_ids("main", SCENE, &BTreeSet::new(), &Shorthands::default()).source;
    let anchor = anchor(&frozen, 2);
    assert_eq!(anchor.beat_id.as_deref(), Some("main_003"));
    let edited = frozen
        .replace("I waited for you.", "Entirely new words.")
        .replace(
            "<!-- @id main_002 -->\n**Rin**: You came.\n\n",
            "## later\n",
        );
    let found = project(&edited).find_beat(&anchor).unwrap();
    assert_eq!((found.label.as_str(), found.ordinal), ("later", Some(0)));
    assert_eq!(found.level, MatchLevel::Id);
}

#[test]
fn a_deleted_beat_falls_back_to_its_label() {
    assert_eq!(
        found(3, "## start\nShort.\n\n@ending done\n"),
        (None, MatchLevel::LabelStart)
    );
    let gone = project("## begin\nShort.\n\n@ending done\n").find_beat(&anchor(SCENE, 0));
    assert_eq!(gone, None);
}

#[test]
fn repeated_text_prefers_the_nearest() {
    let scene = "## start\n……\n\nA.\n\n……\n\nB.\n\n……\n\n@ending done\n";
    let anchor = anchor(scene, 2);
    assert_eq!(project(scene).find_beat(&anchor).unwrap().ordinal, Some(2));
}

#[test]
fn every_stop_is_a_beat() {
    let scene = "## start\n@wait 1s\n@video op\n@video rain loop=true\n@if met\nA.\n@else\nB.\n@endif\n@choice\n- Name -> @call logic:log()\n- Go -> @jump #start\n@call logic:log()\n@ending done\n";
    let project = project(scene);
    let kinds: Vec<_> = project.scene("main").unwrap().beats()[0]
        .beats
        .iter()
        .map(|beat| beat.kind)
        .collect();
    use BeatKind::*;
    assert_eq!(
        kinds,
        [Wait, Video, Narration, Narration, Choice, Call, Call]
    );
}

#[test]
fn a_cursor_finds_its_beat() {
    let project = project(SCENE);
    let scene = project.scene("main").unwrap();
    let at = |line, column| scene.anchor_at(scene.offset(line, column)).unwrap().ordinal;
    assert_eq!(
        (at(1, 1), at(2, 5), at(4, 1), at(5, 1), at(10, 1)),
        (0, 0, 1, 2, 3)
    );
}

#[test]
fn staging_above_the_first_label_hides_no_beat() {
    let project = project("@bgm parting\n\n## start\nThe roof is empty.\n");
    let scene = project.scene("main").unwrap();
    let anchor = scene.anchor_at(scene.offset(3, 1)).unwrap();
    assert_eq!((anchor.label.as_str(), anchor.ordinal), ("start", 0));
    assert_eq!(project.find_beat(&anchor).unwrap().ordinal, Some(0));
}

#[test]
fn freezing_adds_only_id_lines() {
    let source = "## start\r\n  @if met\r\n  A.\r\n  @endif\r\n<!-- @id main_007 -->\r\nB.\r\n\r\n@choice\r\n- x -> @jump #start\r\n";
    let frozen = freeze_ids(
        "main",
        source,
        &BTreeSet::from(["main_009".to_owned()]),
        &Shorthands::default(),
    );
    assert_eq!(frozen.added, ["main_010", "main_011"]);
    let kept: String = frozen
        .source
        .split_inclusive('\n')
        .filter(|line| !frozen.added.iter().any(|id| line.contains(id)))
        .collect();
    assert_eq!(kept, source);
    assert!(frozen.source.contains("  <!-- @id main_010 -->\r\n  A."));
    assert_eq!(parse_scene("", &frozen.source).diagnostics, []);
    let again = freeze_ids(
        "main",
        &frozen.source,
        &BTreeSet::new(),
        &Shorthands::default(),
    );
    assert_eq!((again.added.len(), again.source), (0, frozen.source));
}
