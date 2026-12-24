//! The map of the story, and going back to where it leads.

use std::sync::Arc;

use kuroko_project::NodeId;
use kuroko_script::Value;
use kuroko_vm::{MapPart, PersistentStore, SaveInfo, StoryMap, Visits, Vm};

use crate::{MANIFEST, go_on, source, story_of, text};

/// A VM of `scene` whose map is `flowchart`.
fn mapped(flowchart: &str, scene: &str) -> Vm {
    let manifest = MANIFEST.replace(
        "\"variables\"",
        &format!("\"flowchart\": {flowchart},\n  \"variables\""),
    );
    let story = story_of(&source(scene).with("kuroko.json", manifest));
    let mut vm = Vm::new(story, PersistentStore::default());
    vm.start().unwrap();
    vm
}

const LOOP: &str = "---\ntitle: The roof\n---\n\n## start | A day\n\n@bg roof\nThe day begins.\n\n@jump #day\n\n\
    ## day\n\n@set love += 1\nLove is {{love}}.\n\n@call #aside\nBack again.\n\n\
    @choice\n- Again -> @jump #day\n- Stop -> @jump #route\n- Give up -> @jump #bad\n\n\
    ## route\n\n@if love > 2\n@jump #good\n@else\n@jump #bad\n@endif\n\n\
    ## good | A good day\n\nWell.\n\n@ending good \"The good end\"\n\n\
    ## bad\n\nOh.\n\n@ending bad\n\n\
    ## aside | An aside\n\n@wait 1s\n\nAn aside.\n\n@return\n";

/// Goes on until the current line begins with `words`.
fn until(vm: &mut Vm, words: &str, choice: usize) {
    for _ in 0..50 {
        if matches!(vm.view().beat, kuroko_vm::Beat::Line(_)) && text(vm).starts_with(words) {
            return;
        }
        go_on(vm, choice).unwrap();
    }
    panic!("the story does not come to {words:?}");
}

fn part<'a>(map: &'a StoryMap, title: &str) -> &'a MapPart {
    let mut parts = map.parts.iter();
    let part = parts.find(|part| part.title.as_deref() == Some(title));
    part.unwrap_or_else(|| panic!("no part is called {title:?}"))
}

#[test]
fn going_back_from_the_map_is_loading_a_save_made_there() {
    let mut vm = mapped(r#""visited""#, LOOP);
    until(&mut vm, "Love is 1", 0);
    vm.step_advance().unwrap();
    until(&mut vm, "Love is 2", 0);
    let slot = vm.save(SaveInfo::default()).unwrap();
    until(&mut vm, "Back", 0);
    let before = vm.persistent().clone();

    let mut loaded = Vm::new(Arc::clone(vm.story()), before.clone());
    let level = loaded.load(&slot).unwrap().level;
    let outcome = vm.revisit("main#day").unwrap();
    assert!(outcome.transition.instant);
    assert_eq!(outcome.level, level);
    assert_eq!(vm.vars().get("love"), Some(&Value::Int(2)));
    assert_eq!((vm.vars(), vm.stage()), (loaded.vars(), loaded.stage()));
    assert_eq!(vm.decisions(), loaded.decisions());
    assert_eq!(vm.snapshot(), loaded.snapshot());
    assert_eq!(vm.view().beat, loaded.view().beat);
    assert_eq!(vm.view().rollback, 0);
    // What the player knows stays, and both go on alike.
    assert_eq!(vm.persistent().seen_beats, before.seen_beats);
    for choice in [0, 0, 0, 0, 1, 0] {
        let (a, b) = (
            go_on(&mut vm, choice).unwrap(),
            go_on(&mut loaded, choice).unwrap(),
        );
        assert_eq!((a.view.beat, vm.vars()), (b.view.beat, loaded.vars()));
    }
}

#[test]
fn a_visit_is_of_the_first_that_is_shown_there() {
    // The label it calls comes first, and is a part of its own.
    let scene = "## start\n@set love = 5\n@call #aside\nOne.\n\nTwo.\n@jump #start\n\n\
                 ## aside\n@wait 1s\nAside.\n@return\n";
    let mut vm = mapped(r#""full""#, scene);
    until(&mut vm, "Two", 0);
    let said = |vm: &Vm, label: &str| vm.visit(&NodeId::new("main", label)).map(|v| v.summary);
    assert_eq!(said(&vm, "start").as_deref(), Some("One."));
    assert_eq!(said(&vm, "aside").as_deref(), Some("Aside."));
    // Going back in between forgets nothing.
    vm.rollback(1).unwrap();
    vm.step_advance().unwrap();
    assert_eq!(said(&vm, "start").as_deref(), Some("One."));
    // From the called label the story goes back where it was called.
    vm.revisit("main#aside").unwrap();
    assert_eq!(text(&vm), "Aside.");
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "One.");
    assert!(vm.revisit("main#nowhere").is_err() && vm.revisit("start").is_err());
    assert_eq!(text(&vm), "One.");
}

#[test]
fn visits_are_kept_by_themselves() {
    let mut vm = mapped(r#""visited""#, LOOP);
    until(&mut vm, "An aside", 0);
    let visits = vm.persistent().visits.clone();
    assert_eq!(visits.len(), 3);
    let profile = serde_json::to_string(vm.persistent()).unwrap();
    assert!(!profile.contains("visits"));

    let kept = serde_json::to_vec(&visits).unwrap();
    let read = Visits::read(&kept).unwrap();
    assert_eq!(serde_json::to_vec(&read).unwrap(), kept);
    assert_eq!((visits.changes(), read.changes()), (3, 0));
    let mut few = visits;
    few.keep_newest(1);
    let mut later = Vm::new(Arc::clone(vm.story()), PersistentStore::default());
    later.persistent_mut().visits = few;
    later.revisit("main#aside").unwrap();
    assert_eq!((later.vars(), later.stage()), (vm.vars(), vm.stage()));
    assert!(later.revisit("main#start").is_err());

    let newer = String::from_utf8(kept.clone())
        .unwrap()
        .replace("\"format\":2", "\"format\":99");
    assert_eq!(Visits::read(newer.as_bytes()), None);
    assert_eq!(Visits::read(&kept[..kept.len() - 4]), None);
    // A game without a map keeps nothing.
    let mut vm = crate::vm(LOOP);
    vm.start().unwrap();
    assert!(vm.persistent().visits.is_empty() && vm.story_map().is_none());
}

#[test]
fn the_map_shows_what_was_read_and_how_much_there_is() {
    let mut vm = mapped(r#""visited""#, LOOP);
    let map = vm.story_map().unwrap();
    // `route` only leads on: it is no part of the story.
    assert_eq!((map.parts.len(), map.seen, map.count), (1, 1, 5));
    assert_eq!((map.endings_seen, map.endings), (0, 2));
    let start = part(&map, "A day");
    assert_eq!(start.id.as_deref(), Some("main#start"));
    assert_eq!(start.scene.as_deref(), Some("The roof"));
    assert_eq!(start.said.as_deref(), Some("The day begins."));
    let picture = start
        .picture
        .as_ref()
        .and_then(|picture| picture.path.as_deref());
    assert_eq!(picture, Some("assets/bg/roof.png"));
    assert!(start.here && start.revisit && start.open == 1);

    until(&mut vm, "Back", 0);
    for _ in 0..2 {
        go_on(&mut vm, 1).unwrap();
    }
    assert_eq!(text(&vm), "Oh.");
    go_on(&mut vm, 0).unwrap();
    let map = vm.story_map().unwrap();
    assert_eq!((map.parts.len(), map.seen, map.endings_seen), (4, 4, 1));
    // One without a title has that of its scene.
    let day = &map.parts[1];
    assert_eq!(
        (day.title.as_deref(), day.scene.as_deref()),
        (Some("The roof"), None)
    );
    assert_eq!((day.id.as_deref(), day.open), (Some("main#day"), 1));
    let bad = map
        .parts
        .iter()
        .find(|part| part.id.as_deref() == Some("main#bad"))
        .unwrap();
    assert_eq!(bad.endings[0].title.as_deref(), Some("bad"));
    assert!(bad.endings[0].reached);
    let ways: Vec<_> = map
        .ways
        .iter()
        .map(|way| {
            let id = |at: usize| map.parts[at].id.clone().unwrap().replace("main#", "");
            format!(
                "{}{}{}",
                id(way.from),
                if way.call { "=>" } else { "->" },
                id(way.to)
            )
        })
        .collect();
    assert_eq!(ways, ["start->day", "day->bad", "day=>aside"]);
    assert!(map.parts.windows(2).all(|pair| pair[0].x <= pair[1].x));
    assert!(
        map.parts
            .iter()
            .all(|part| part.x + map.card.0 <= map.size.0)
    );
}

#[test]
fn a_full_map_says_only_that_there_is_more() {
    let vm = mapped(r#"{ "show": "full", "hidden": ["main#aside"] }"#, LOOP);
    let map = vm.story_map().unwrap();
    assert_eq!(
        (map.parts.len(), map.seen, map.count, map.ways.len()),
        (4, 1, 4, 3)
    );
    let unread: Vec<_> = map.parts.iter().filter(|part| part.id.is_none()).collect();
    assert_eq!(unread.len(), 3);
    for part in unread {
        let nothing = MapPart {
            x: part.x,
            y: part.y,
            ..MapPart::default()
        };
        assert_eq!(*part, nothing);
    }
}

/// A player who had read the story before it had a map.
#[test]
fn a_part_that_was_read_before_is_on_the_map() {
    let mut vm = crate::vm(LOOP);
    vm.start().unwrap();
    until(&mut vm, "Back", 0);
    let profile = vm.persistent().clone();
    let mapped = mapped(r#""visited""#, LOOP);
    let vm = Vm::new(Arc::clone(mapped.story()), profile);
    let map = vm.story_map().unwrap();
    assert_eq!(map.seen, 3);
    assert!(
        map.parts
            .iter()
            .all(|part| !part.revisit && !part.here && part.said.is_none())
    );
    // What the script has there stands for what was seen.
    assert!(part(&map, "A day").picture.is_some());
}
