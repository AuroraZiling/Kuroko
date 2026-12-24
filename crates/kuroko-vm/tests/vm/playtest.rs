use kuroko_project::BeatKind;
use kuroko_script::Code;
use kuroko_vm::{PlaytestLimits, PlaytestRunner};
use serde_json::json;

use crate::{RICH, days, int, story};

fn runner(scene: &str) -> PlaytestRunner {
    PlaytestRunner::new(story(scene))
}

#[test]
fn a_route_is_played_with_mocked_calls() {
    let report = runner(RICH).route(&[0, 1], &[], &[]);
    assert!(report.finished && report.stopped.is_none());
    assert_eq!(report.ending.unwrap().id, "good");
    assert_eq!((report.used, report.notices.len()), (2, 0));
    assert_eq!(report.vars.get("love"), Some(&int(3)));
    let texts: Vec<_> = report.steps.iter().map(|step| step.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "You came, Yuma. Good.",
            "ui:NameInput",
            "Wind.",
            "",
            "First.",
            "Second.",
            "Third.",
            "Fin.",
            ""
        ]
    );
    let menu = &report.steps[3];
    assert_eq!(
        (menu.kind, menu.chosen, menu.line),
        (BeatKind::Choice, Some(0), 18)
    );
    assert_eq!(menu.options[&2], "Leave");
    assert_eq!(report.steps[0].speaker.as_deref(), Some("Rin"));
}

#[test]
fn a_route_may_stop_at_a_menu_or_go_wrong() {
    let runner = runner(RICH);
    let report = runner.route(&[], &[], &[]);
    assert!(!report.finished);
    assert_eq!(report.stopped.as_deref(), Some("the route ends at a menu"));
    assert_eq!(report.steps.last().unwrap().options.len(), 3);
    let report = runner.route(&[7], &[], &[]);
    assert_eq!(report.stopped.as_deref(), Some("option 7 cannot be chosen"));
    let report = runner.route(&[2, 0, 0], &[], &[]);
    assert!(report.finished);
    assert_eq!(
        report.notices,
        ["the story ended with 2 choices of the route left"]
    );
}

#[test]
fn a_sweep_finds_every_ending_and_its_route() {
    let runner = runner(RICH);
    let sweep = runner.sweep();
    assert!(sweep.passed() && sweep.complete);
    assert_eq!(sweep.endings.len(), 2);
    // Every reported route is a real one, and the nearest: two choices at most.
    for ending in &sweep.endings {
        let route = ending.route.as_ref().unwrap();
        assert!(route.len() <= 2, "{route:?}");
        let played = runner.route(route, &[], &[]);
        assert_eq!(played.ending.as_ref(), Some(&ending.ending));
    }
    // "Lucky." too, which the mocked roll rules out.
    assert_eq!(sweep.beats, sweep.beats_reached);
    assert!(sweep.unreached.is_empty());
}

#[test]
fn endings_behind_earlier_playthroughs_are_found() {
    let scene = "Hi.\n\n@choice\n- A -> @set persistent.runs += 1; @jump #a\n- B [if: persistent.runs >= 1] -> @set persistent.cleared = true; @jump #b\n- C [if: persistent.cleared] -> @jump #c\n\n## a\n@ending a\n\n## b\n@ending b\n\n## c\n@ending c\n";
    let sweep = runner(scene).sweep();
    let found: Vec<_> = sweep
        .endings
        .iter()
        .map(|e| (e.ending.id.as_str(), e.playthrough))
        .collect();
    assert_eq!(found, [("a", Some(1)), ("b", Some(2)), ("c", Some(3))]);
    assert!(sweep.passed());
}

#[test]
fn unreachable_endings_fail_the_sweep() {
    let sweep = runner(
        "Hi.\n\n@if met\n@ending never \"Never\"\n@endif\nBye.\n\n## lost\nLost.\n\n@return\n",
    )
    .sweep();
    assert!(!sweep.passed());
    assert!(!sweep.endings[0].reached);
    assert_eq!(
        sweep.unreached.len(),
        0,
        "`lost` follows by falling through"
    );
    assert_eq!(sweep.silent_ends.len(), 1);
    assert_eq!(sweep.silent_ends[0].line, 9);
}

#[test]
fn e005_loops_without_a_way_out() {
    for (scene, line) in [
        ("## start\n@set met = !met\n@jump #start\n", 2..=3),
        ("## start\n@wait 1s\n@jump #start\n", 2..=2),
        (
            "## start\nAgain.\n\n@set love = (love + 1) % 3\n@jump #start\n",
            2..=2,
        ),
        (
            "## start\nHi.\n\n@choice\n- Loop -> @jump #loop\n- End -> @jump #end\n\n## loop\nLoop.\n\n@jump #loop\n\n## end\n@ending done\n",
            9..=9,
        ),
    ] {
        let runner = runner(scene);
        let sweep = runner.sweep();
        let [found] = &sweep.diagnostics[..] else {
            panic!("{scene}: {sweep:#?}")
        };
        assert_eq!(found.code, Code::InfiniteLoop);
        assert!(line.contains(&found.line), "{scene}: {found:?}");
        assert!(!sweep.passed());
        let route = runner.route(&[0], &[], &[]);
        assert_eq!(route.diagnostics.len(), 1, "{scene}");
        assert!(!route.finished);
    }
}

#[test]
fn loops_with_a_way_out_are_fine() {
    let menu =
        "## start\n@choice\n- Again -> @jump #start\n- End -> @jump #end\n\n## end\n@ending done\n";
    let counter = "## start\nAgain {{love}}.\n\n@set love += 1\n@if love < 10\n@jump #start\n@endif\n@ending done\n";
    for scene in [menu, counter] {
        let sweep = runner(scene).sweep();
        assert!(sweep.passed(), "{sweep:#?}");
    }
    // Only a real result could end this loop, so it is a note, not an error.
    let mocked =
        "## start\n@call logic:count() -> love\n@if love < 5\n@jump #start\n@endif\n@ending done\n";
    let sweep = runner(mocked).sweep();
    assert!(sweep.diagnostics.is_empty());
    let [loops, one] = &sweep.notices[..] else {
        panic!("{sweep:#?}")
    };
    assert!(loops.contains("the story loops here"), "{loops}");
    assert!(one.contains("`other_mock_returns`"), "{one}");
}

/// Plays the way to every ending of `scene`, and gives what its calls return.
fn returns_to_endings(scene: &str) -> Vec<(String, Vec<serde_json::Value>)> {
    let runner = runner(scene);
    let sweep = runner.sweep();
    assert!(sweep.passed() && sweep.complete, "{sweep:#?}");
    assert!(sweep.notices.is_empty() && sweep.unreached.is_empty());
    let ways = sweep.endings.into_iter().map(|ending| {
        let returns = serde_json::to_value(&ending.returns).unwrap();
        let returns = returns.as_array().unwrap().clone();
        let played = runner.route(&ending.route.unwrap(), &returns, &[]);
        assert_eq!(played.ending.as_ref(), Some(&ending.ending));
        assert!(played.notices.is_empty(), "{played:#?}");
        (ending.ending.id, returns)
    });
    ways.collect()
}

#[test]
fn every_result_of_a_call_is_tried() {
    let scene = "## start\n@call logic:duel() -> name\n@if name == \"won\"\n@jump #won\n@elif name == \"fled\"\n@jump #fled\n@endif\n@ending lost\n\n## won\n@ending won\n\n## fled\n@ending fled\n";
    let mut ways = returns_to_endings(scene);
    ways.sort_by(|a, b| a.0.cmp(&b.0));
    let way = |id: &str, returns: &[&str]| {
        let returns = returns.iter().map(|value| json!(value)).collect();
        (id.to_owned(), returns)
    };
    assert_eq!(
        ways,
        [
            way("fled", &["fled"]),
            way("lost", &[]),
            way("won", &["won"])
        ]
    );
    // The mocks before a result are named, those after it are not.
    let scene = "## start\n@call logic:roll(dc=1) -> met\n@call ui:NameInput() -> name\n@call logic:log()\n@call logic:roll(dc=1) -> met\n@call ui:NameInput() -> name\n@if met\n@ending good\n@endif\n@ending bad\n";
    assert_eq!(
        returns_to_endings(scene),
        [
            ("bad".to_owned(), vec![]),
            (
                "good".to_owned(),
                vec![json!(false), json!("Mock"), json!(true)]
            ),
        ]
    );
}

#[test]
fn a_way_with_the_mocks_is_better_than_a_shorter_one() {
    let scene = "## start\n@call logic:roll(dc=1) -> met\n@if met\n@jump #end\n@endif\n@choice\n- A -> @jump #end\n- B -> @jump #start\n\n## end\n@ending done\n";
    assert_eq!(returns_to_endings(scene), [("done".to_owned(), vec![])]);
}

#[test]
fn a_result_that_decides_nothing_is_not_tried() {
    let scene = "## start\n@call logic:roll(dc=1) -> met\nIt is {{met}}.\n\n@call logic:count() -> love\n@if met && false\n@jump #never\n@endif\n@ending done\n\n## never\n@ending never\n";
    let sweep = runner(scene).sweep();
    assert_eq!(sweep.states, 1, "the condition asks for `met`");
    assert!(sweep.notices.is_empty(), "{:?}", sweep.notices);
    let scene = scene
        .replace("met && false", "cleared_not_met")
        .replace("cleared_not_met", "items == [1]");
    assert_eq!(runner(&scene).sweep().states, 0);
}

#[test]
fn a_call_with_nothing_but_its_mock_is_told_of() {
    let scene =
        "## start\n@call logic:count() -> love\n@if love > 5\n@ending high\n@endif\n@ending low\n";
    let sweep = runner(scene).sweep();
    assert!(!sweep.passed());
    let [notice] = &sweep.notices[..] else {
        panic!("{sweep:#?}")
    };
    assert!(notice.contains("what `logic:count` returns"), "{notice}");
    // The route still takes any result of the right type.
    let played = runner(scene).route(&[], &[json!(6)], &[]);
    assert_eq!(played.ending.unwrap().id, "high");
    assert_eq!(played.steps[0].returned, Some(json!(6)));
    let played = runner(scene).route(&[], &[json!("six")], &[]);
    assert!(played.stopped.unwrap().contains("logic:count"));
    let played = runner(scene).route(&[], &[json!(1), json!(2)], &[]);
    assert_eq!(
        played.notices,
        ["the story ended with 1 results for calls left"]
    );
}

#[test]
fn a_route_may_ask_the_same_again() {
    let scene =
        "## start\n@call logic:roll(dc=1) -> met\n@if !met\n@jump #start\n@endif\n@ending done\n";
    let runner = runner(scene);
    let tries = [false, false, false, true].map(|tried| json!(tried));
    let played = runner.route(&[], &tries, &[]);
    assert!(
        played.finished && played.diagnostics.is_empty(),
        "{played:#?}"
    );
    assert_eq!(played.steps.len(), 4);
    assert!(
        !runner.route(&[], &[], &[]).finished,
        "the mock never leads out"
    );
    assert!(runner.sweep().passed());
}

#[test]
fn sweeps_are_bounded() {
    let scene = "## start\n@choice\n- More -> @set love += 1; @jump #start\n- Less -> @set love -= 1; @jump #start\n- Out [if: love > 9999] -> @jump #out\n\n## out\n@ending out\n";
    let limits = PlaytestLimits {
        beats: 500,
        ..PlaytestLimits::default()
    };
    let sweep = PlaytestRunner::with_limits(story(scene), limits).sweep();
    assert!(!sweep.complete);
    assert!(sweep.states <= 500);
}

#[test]
fn choices_that_no_longer_matter_are_no_reason_to_try_again() {
    // 2^40 playthroughs, of which only the last day's choice makes any two
    // differ.
    let end = "@if day39\n@ending good\n@else\n@ending bad\n@endif\n";
    let runner = PlaytestRunner::new(days(40, end));
    let sweep = runner.sweep();
    assert!(sweep.passed() && sweep.complete, "{sweep:#?}");
    assert_eq!(sweep.beats_reached, sweep.beats);
    for ending in &sweep.endings {
        let played = runner.route(ending.route.as_ref().unwrap(), &[], &[]);
        assert_eq!(played.ending.as_ref(), Some(&ending.ending));
    }
}

#[test]
fn what_a_choice_decides_much_later_is_still_found() {
    // `day0` matters through `met` alone, and `met` only at the end.
    let end = "@set met = day0 && !day1\n\nThe end.\n\n@if met\n@ending good\n@else\n@ending bad\n@endif\n";
    let runner = PlaytestRunner::new(days(20, end));
    let sweep = runner.sweep();
    assert!(sweep.passed() && sweep.complete, "{sweep:#?}");
    let good = sweep.endings.iter().find(|e| e.ending.id == "good");
    let route = good.and_then(|good| good.route.as_ref()).unwrap();
    assert_eq!(route[..2], [0, 1]);
    // A division by zero is told of, though nothing asks for its result.
    let end = "@set love = 6 / love\n\nThe end.\n\n@ending done\n";
    let sweep = PlaytestRunner::new(days(3, end)).sweep();
    assert!(sweep.notices[0].contains("division by zero"), "{sweep:#?}");
}

#[test]
fn a_story_too_large_to_try_is_seen_to_its_end() {
    // Every choice still matters on the last page.
    let mut end = String::new();
    for day in 0..30 {
        end += &format!("@if day{day}\nYes, on day {day}.\n@else\nNo, on day {day}.\n@endif\n");
    }
    end += "@if love > 300\n@ending good\n@else\n@ending bad\n@endif\n";
    let limits = PlaytestLimits {
        beats: 20_000,
        ..PlaytestLimits::default()
    };
    let runner = PlaytestRunner::with_limits(days(30, &end), limits);
    let sweep = runner.sweep();
    assert!(!sweep.complete);
    assert!(sweep.passed(), "{:#?}", sweep.endings);
    assert_eq!(sweep.beats_reached, sweep.beats);
    for ending in &sweep.endings {
        let played = runner.route(ending.route.as_ref().unwrap(), &[], &[]);
        assert_eq!(played.ending.as_ref(), Some(&ending.ending));
    }
}
