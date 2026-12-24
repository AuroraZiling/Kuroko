//! Scenes that are read again.

use std::sync::Arc;

use kuroko_script::Value;
use kuroko_vm::{Beat, PersistentStore, PlaytestRunner, Story, Vm};

use crate::{MANIFEST, go_on, source, story_of, text};

const DATE: &str = "## start\n\nBefore.\n\n@jump #date\n\n\
    ## date\n\n@set love += 1\nWe meet. {{love}}\n\n@call #talk\n@choice\n- Kiss -> @jump #kiss\n- Leave -> @jump #home\n\n\
    ## kiss\n\n@cg kiss\nA kiss.\n\n@if love > 9\nAgain.\n@jump #kiss\n@endif\n\nThe end of it.\n\n\
    ## home\n\nAt home.\n\n@ending home\n\n\
    ## talk\n\n@set persistent.runs += 1\nA talk.\n\n@return\n";

const REPLAYS: &str = r#""replays": [
    { "title": "The date", "scene": "main", "first": "date", "last": "kiss", "variables": { "love": 4 } },
    { "title": "Home", "scene": "main", "first": "home" },
    { "title": "Nowhere", "scene": "main", "first": "home", "last": "date" }
  ], "flowchart": "full""#;

fn story() -> Arc<Story> {
    let manifest = MANIFEST.replace("\"variables\"", &format!("{REPLAYS},\n  \"variables\""));
    story_of(&source(DATE).with("kuroko.json", manifest))
}

#[test]
fn a_replay_is_the_part_of_the_story_from_one_label_to_another() {
    let story = story();
    let replay = Arc::new(story.replay(0).unwrap());
    let mut vm = Vm::new(replay, PersistentStore::default());
    vm.start().unwrap();
    assert_eq!(text(&vm), "We meet. 5");
    vm.step_advance().unwrap();
    // What it calls belongs to it.
    assert_eq!(text(&vm), "A talk.");
    vm.step_advance().unwrap();
    let mut away = vm.clone();
    vm.choose(0).unwrap();
    assert_eq!(text(&vm), "A kiss.");
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "The end of it.");
    vm.rollback(1).unwrap();
    vm.step_advance().unwrap();
    // The label goes on to another one: that is the end.
    vm.step_advance().unwrap();
    assert_eq!(vm.ending().unwrap().ending, None);
    // Another way out of it is one too.
    away.choose(1).unwrap();
    assert!(away.ending().is_some());
    assert!(story.replay(2).is_none() && story.replay(3).is_none());
}

#[test]
fn the_end_of_a_label_that_is_replayed_alone() {
    let story = story();
    let mut vm = Vm::new(
        Arc::new(story.replay(1).unwrap()),
        PersistentStore::default(),
    );
    vm.start().unwrap();
    assert_eq!(text(&vm), "At home.");
    assert_eq!(vm.vars().get("love"), Some(&Value::Int(0)));
    vm.step_advance().unwrap();
    assert_eq!(vm.ending().unwrap().ending.as_deref(), Some("home"));
}

#[test]
fn a_replay_opens_when_it_was_read_to_its_end() {
    let story = story();
    let mut vm = Vm::new(Arc::clone(&story), PersistentStore::default());
    let opens = |vm: &Vm| [0, 1].map(|replay| story.replay_opens(replay, vm.persistent()));
    vm.start().unwrap();
    while !matches!(&vm.view().beat, Beat::Line(_)) || text(&vm) != "The end of it." {
        assert_eq!(opens(&vm), [false; 2]);
        go_on(&mut vm, 0).unwrap();
    }
    assert_eq!(opens(&vm), [false; 2]);
    vm.step_advance().unwrap();
    assert_eq!(opens(&vm), [true, false]);
    vm.step_advance().unwrap();
    assert_eq!(opens(&vm), [true, true]);

    // It stays open when its lines are written anew, and it opens for those who
    // had read it before there were replays.
    let mut later = vm.persistent().clone();
    later.seen_beats.clear();
    assert!(story.replay_opens(0, &later));
    let mut before = vm.persistent().clone();
    before.replays.clear();
    assert!(story.replay_opens(0, &before));
    // Who came to the end another way has not read all of it.
    before.seen_beats.retain(|key| !key.contains("#date"));
    assert!(!story.replay_opens(0, &before));
}

#[test]
fn a_replay_leaves_no_trace() {
    let story = story();
    let mut vm = Vm::new(Arc::clone(&story), PersistentStore::default());
    vm.start().unwrap();
    vm.step_advance().unwrap();
    let profile = vm.persistent().clone();
    assert!(!profile.visits.is_empty() && vm.replay(0).is_none());
    let views = vm.replays();
    assert_eq!(
        (views[0].open, &views[0].title, views.len()),
        (false, &None, 3)
    );
    while vm.ending().is_none() {
        go_on(&mut vm, 0).unwrap();
    }
    assert_eq!(vm.replays()[0].title.as_deref(), Some("The date"));
    let (profile, before) = (vm.persistent().clone(), vm.snapshot());
    let mut replay = vm.replay(0).unwrap();
    replay.start().unwrap();
    assert!(replay.story_map().is_none() && replay.persistent().visits.is_empty());
    while replay.ending().is_none() {
        go_on(&mut replay, 0).unwrap();
    }
    let back = vm.come_back(&replay);
    assert!(back.instant && back.frames[0].snapshot == before);
    assert_eq!(*vm.persistent(), profile);
}

#[test]
fn a_playtest_reads_every_replay() {
    let found = PlaytestRunner::new(story()).replays();
    let told: Vec<_> = found
        .iter()
        .map(|found| (found.title.as_str(), found.beats, found.problem.as_deref()))
        .collect();
    assert_eq!(
        told,
        [
            ("The date", 5, None),
            ("Home", 1, None),
            (
                "Nowhere",
                0,
                Some("no way leads from `main#home` to `main#date`")
            ),
        ]
    );
}
