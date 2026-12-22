use kuroko_project::BeatKind;
use kuroko_script::Code;
use kuroko_vm::{PlaytestLimits, PlaytestRunner};

use crate::{RICH, int, story};

fn runner(scene: &str) -> PlaytestRunner {
    PlaytestRunner::new(story(scene))
}

#[test]
fn a_route_is_played_with_mocked_calls() {
    let report = runner(RICH).route(&[0, 1]);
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
    let report = runner.route(&[]);
    assert!(!report.finished);
    assert_eq!(report.stopped.as_deref(), Some("the route ends at a menu"));
    assert_eq!(report.steps.last().unwrap().options.len(), 3);
    let report = runner.route(&[7]);
    assert_eq!(report.stopped.as_deref(), Some("option 7 cannot be chosen"));
    let report = runner.route(&[2, 0, 0]);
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
        let played = runner.route(route);
        assert_eq!(played.ending.as_ref(), Some(&ending.ending));
    }
    // Only "Lucky.", which the mocked roll rules out, is never shown.
    assert_eq!(sweep.beats - sweep.beats_reached, 1);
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
        let route = runner.route(&[0]);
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
        "## start\n@call logic:roll(dc=1) -> met\n@if !met\n@jump #start\n@endif\n@ending done\n";
    let sweep = runner(mocked).sweep();
    assert!(sweep.diagnostics.is_empty());
    assert_eq!(sweep.notices.len(), 1);
}

#[test]
fn sweeps_are_bounded() {
    let scene = "## start\n@choice\n- More -> @set love += 1; @jump #start\n- Less -> @set love -= 1; @jump #start\n";
    let limits = PlaytestLimits {
        beats: 500,
        ..PlaytestLimits::default()
    };
    let sweep = PlaytestRunner::with_limits(story(scene), limits).sweep();
    assert!(!sweep.complete);
    assert!(sweep.states <= 500);
}
