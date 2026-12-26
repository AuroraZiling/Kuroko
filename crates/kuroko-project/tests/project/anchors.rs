use std::collections::BTreeSet;

use kuroko_project::{BeatAnchor, BeatKind, MatchLevel, Project, TracedBeat, freeze_ids};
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

/// Three lines, of which the first and the last are the same.
const TWINS: &str =
    "## start\nOne.\n\n**Rin**: You came.\n\n**Rin**: You came.\n\nTwo.\n\n@ending done\n";

/// What becomes of the beat `ordinal` of `scene` when it is `edited`.
fn traced(scene: &str, ordinal: usize, edited: &str) -> TracedBeat {
    let held = project(scene).hold_beat(&anchor(scene, ordinal)).unwrap();
    project(edited).trace_beat(&held)
}

/// The position of the beat when it is still the same.
fn kept(scene: &str, ordinal: usize, edited: &str) -> Option<usize> {
    match traced(scene, ordinal, edited) {
        TracedBeat::Same { anchor } => Some(anchor.ordinal),
        _ => None,
    }
}

#[test]
fn a_held_beat_is_followed_through_edits_around_it() {
    assert_eq!(kept(TWINS, 1, TWINS), Some(1));
    let below = TWINS.replace("Two.", "Three.\n\nFour.");
    assert_eq!(kept(TWINS, 1, &below), Some(1));
    let above = TWINS.replace("One.\n", "Zero.\n\nOne.\n\n@wait 1s\n");
    assert_eq!(
        (kept(TWINS, 1, &above), kept(TWINS, 2, &above)),
        (Some(3), Some(4))
    );
    let named = TWINS.replace("## start\n", "## start\nZero.\n\n## later\n");
    let TracedBeat::Same { anchor } = traced(TWINS, 2, &named) else {
        panic!("the label was put in above it");
    };
    assert_eq!((anchor.label.as_str(), anchor.ordinal), ("later", 2));
}

#[test]
fn a_held_beat_is_never_taken_for_its_twin() {
    // `find_beat` goes on at the other one, which is fine for reading.
    let edited = TWINS.replacen("You came.", "The register is full.", 1);
    assert_eq!(
        project(&edited)
            .find_beat(&anchor(TWINS, 1))
            .unwrap()
            .ordinal,
        Some(2)
    );
    let TracedBeat::Changed { anchor } = traced(TWINS, 1, &edited) else {
        panic!("it says something else");
    };
    assert_eq!(anchor.ordinal, 1);
    // The other one is where it was.
    assert_eq!(kept(TWINS, 2, &edited), Some(2));

    // Which of the two is left nobody can say.
    let one = TWINS.replacen("**Rin**: You came.\n\n", "", 1);
    assert_eq!(traced(TWINS, 1, &one), TracedBeat::Unclear);
    assert_eq!(traced(TWINS, 2, &one), TracedBeat::Unclear);
    let moved = one.replace("Two.", "Two.\n\n**Rin**: You came.");
    assert_eq!(traced(TWINS, 1, &moved), TracedBeat::Unclear);
    let none = one.replace("**Rin**: You came.\n\n", "");
    assert_eq!(traced(TWINS, 1, &none), TracedBeat::Gone);
}

#[test]
fn an_id_proves_a_held_beat_until_it_is_there_twice() {
    let frozen = freeze_ids("main", TWINS, &BTreeSet::new(), &Shorthands::default()).source;
    let edited = frozen.replacen("You came.", "The register is full.", 1);
    assert_eq!(kept(&frozen, 1, &edited), Some(1));
    // Its line is gone, and that of the other one is none of its.
    let id = "<!-- @id main_002 -->\n";
    let gone = frozen.replace(&format!("{id}**Rin**: You came.\n\n"), "");
    assert_eq!(traced(&frozen, 1, &gone), TracedBeat::Gone);
    let copied = frozen.replace("Two.", &format!("Two.\n\n{id}**Rin**: You came."));
    assert_eq!(kept(&frozen, 1, &copied), Some(1));
    // A line that is given an id is the same line.
    assert_eq!(kept(TWINS, 2, &frozen), Some(2));
}
