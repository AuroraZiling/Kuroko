//! Calls of labels, locals, chance, and what else scripts can say beyond a line.

use std::sync::Arc;

use kuroko_project::{MatchLevel, MemorySource};
use kuroko_script::{Code, Value};
use kuroko_vm::{
    Beat, Decision, LimitView, PersistentStore, PlaytestRunner, SaveInfo, SaveSlot, Story, Vm,
};
use serde_json::json;

use crate::{go_on, int, source, started, story, story_of, text};

/// Calls in calls, with values going in and out.
const NESTED: &str = "## start\n@local mine = 1\nBefore.\n@call #shop(budget=love + 5) -> love\n\
    After: {{love}}, {{local.mine}}.\n@random met_roll = 1..6\n@call other#visit\nBack.\n\
    @if met_roll >= 4\n@ending high\n@endif\n@ending low\n\n\
    ## shop\n@local mine = 10\nShop with {{local.budget}}.\n@call #till(price=local.budget * 2) -> local.price\n\
    Paid {{local.price}}, {{local.mine}}.\n@choice\n- Leave -> @return local.price\n- Haggle -> @jump #haggle\n\n\
    ## haggle\nStill {{local.price}}.\n@return local.price - 1\n\n\
    ## till\nTill {{local.price}}.\n@return local.price + 1\n";

const OTHER: &str = "---\ndefault_mode: nvl\n---\n## visit\nA page.\n\nAnother.\n";

fn nested() -> MemorySource {
    let manifest = crate::MANIFEST.replace(
        "\"met\":",
        "\"met_roll\": { \"type\": \"int\", \"default\": 0 }, \"met\":",
    );
    source(NESTED)
        .with("kuroko.json", &manifest)
        .with("scenes/other.scene.md", OTHER)
}

fn save(vm: &Vm) -> SaveSlot {
    let info = SaveInfo {
        timestamp_ms: 0,
        thumbnail: None,
    };
    vm.save(info).unwrap()
}

/// The lines up to the end, with the last option of every menu.
fn lines(vm: &mut Vm) -> Vec<String> {
    let mut lines = Vec::new();
    while vm.ending().is_none() {
        if let Beat::Line(_) = &vm.view().beat {
            lines.push(text(vm));
        }
        go_on(vm, 1).unwrap();
    }
    lines
}

#[test]
fn a_called_label_goes_back_to_where_it_was_called() {
    let story = story_of(&nested());
    let mut vm = Vm::new(story, PersistentStore::default());
    vm.start().unwrap();
    assert_eq!(
        lines(&mut vm),
        [
            "Before.",
            "Shop with 5.",
            "Till 10.",
            "Paid 11, 10.",
            "Still 11.",
            "After: 10, 1.",
            "A page.",
            "Another.",
            "Back.",
        ]
    );
    assert_eq!(vm.stage().mode, Default::default(), "the mode comes back");
}

#[test]
fn every_beat_of_a_call_can_be_saved_and_gone_back_to() {
    let story = story_of(&nested());
    let mut vm = Vm::new(Arc::clone(&story), PersistentStore::default());
    vm.start_with(3).unwrap();
    let mut passed: Vec<(SaveSlot, String)> = Vec::new();
    while vm.ending().is_none() {
        let slot = save(&vm);
        let mut loaded = Vm::new(Arc::clone(&story), PersistentStore::default());
        let outcome = loaded.load(&slot).unwrap();
        assert_eq!(outcome.level, MatchLevel::Fingerprint);
        assert_eq!(loaded.snapshot(), vm.snapshot());
        assert_eq!(save(&loaded), slot);
        assert_eq!(lines(&mut loaded), lines(&mut vm.clone()));

        // Going back from the end of what was played gives every beat again.
        for (steps, (before, _)) in passed.iter().rev().enumerate() {
            let mut back = vm.clone();
            back.rollback(steps + 1).unwrap();
            assert_eq!(&save(&back), before);
        }
        let shown = match &vm.view().beat {
            Beat::Line(_) => text(&vm),
            _ => String::new(),
        };
        passed.push((slot, shown));
        go_on(&mut vm, 1).unwrap();
    }
    assert_eq!(passed.len(), 10);

    // Studio's cursor finds each of them, with the values of its label.
    let project = story.project();
    for scene in project.scenes() {
        for label in scene.beats() {
            for (ordinal, beat) in label.beats.iter().enumerate() {
                let anchor = scene.anchor(&label.label, ordinal).unwrap();
                let mut jumped = Vm::new(Arc::clone(&story), PersistentStore::default());
                assert!(
                    jumped.jump_to_anchor(&anchor).unwrap().exact,
                    "{}",
                    beat.text
                );
                if let Beat::Line(_) = &jumped.view().beat {
                    let shown = text(&jumped);
                    // The shortest way leaves without haggling.
                    let known = shown == "After: 11, 1.";
                    let known = known || passed.iter().any(|(_, line)| line == &shown);
                    assert!(known, "{shown}");
                }
                let edited = NESTED.replace("Before.", "Once before.\n\nBefore.");
                let source = nested().with("scenes/main.scene.md", &edited);
                let outcome = jumped.reload(story_of(&source)).unwrap().unwrap();
                assert!(outcome.exact, "{}", beat.text);
            }
        }
    }
}

#[test]
fn a_saved_call_survives_edits() {
    let (mut vm, _) = started(
        "## start\n@call #a -> love\n@call #b -> love\nGot {{love}}.\n@ending x\n\n\
         ## a\n@return 1\n\n## b\nIn b.\n@return 2\n",
    );
    let slot = save(&vm);
    assert_eq!(slot.beat.calls[0].target, "main#b");
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "Got 2.");
    let after = |scene: &str| {
        let mut vm = Vm::new(story(scene), PersistentStore::default());
        let level = vm.load(&slot).unwrap().level;
        vm.step_advance().unwrap();
        (level, vm)
    };
    // Its call is now the first one, and what follows it something else.
    let (level, vm) = after(
        "## start\n@call #b -> love\nThen {{love}}.\n@call #a\n@ending x\n\n\
         ## a\n@return 1\n\n## b\nIn b.\n@return 2\n",
    );
    assert_eq!(
        (level, text(&vm)),
        (MatchLevel::Fingerprint, "Then 2.".to_owned())
    );
    // Nothing is called any more: the story ends where it would go back.
    let (level, vm) = after("## start\nHello.\n@ending x\n\n## b\nIn b.\n@return 2\n");
    assert_eq!(level, MatchLevel::LabelStart);
    assert!(vm.ending().is_some());
}

#[test]
fn calls_that_go_nowhere() {
    let (vm, transition) = started("@call #nowhere\nOn.\n");
    assert_eq!(text(&vm), "On.");
    assert!(transition.notices[0].contains("no label `main#nowhere`"));

    let deep = story("## start\n@call #start\n@ending x\n");
    let mut vm = Vm::new(Arc::clone(&deep), PersistentStore::default());
    let error = vm.start().unwrap_err().to_string();
    assert!(error.contains("scenes/main.scene.md:2:1"), "{error}");
    let deep = story("## start\nAgain.\n@call #start\n@ending x\n");
    let runner = PlaytestRunner::new(deep);
    for diagnostics in [
        runner.sweep().diagnostics,
        runner.route(&[], &[], &[]).diagnostics,
    ] {
        assert_eq!(
            (diagnostics[0].code, diagnostics[0].line),
            (Code::InfiniteLoop, 3)
        );
    }
    // An ending ends them all.
    let (mut vm, _) = started("## start\n@call #a\nNever.\n\n## a\nIn a.\n@ending x\n");
    vm.step_advance().unwrap();
    assert_eq!(vm.ending().unwrap().ending.as_deref(), Some("x"));
}

#[test]
fn a_seed_makes_the_same_story() {
    let scene = "## start\n@random love = 1..100\n{{love}}\n@random love = 1..100\n{{love}}\n\
                 @random love = 3..3\n{{love}}\n@random love = 4..love\n{{love}}\n@ending x\n";
    let play = |seed: u32| {
        let mut vm = Vm::new(story(scene), PersistentStore::default());
        vm.start_with(seed).unwrap();
        lines(&mut vm)
    };
    assert_eq!(play(5), play(5));
    assert_ne!(play(5), play(6));
    let rolled = play(5);
    assert_ne!(rolled[0], rolled[1]);
    assert_eq!((rolled[2].as_str(), rolled[3].as_str()), ("3", "3"));

    // Going back and on again changes nothing, nor does loading.
    let mut vm = Vm::new(story(scene), PersistentStore::default());
    vm.start_with(5).unwrap();
    vm.step_advance().unwrap();
    vm.rollback(1).unwrap();
    let mut loaded = Vm::new(story(scene), PersistentStore::default());
    loaded.load(&save(&vm)).unwrap();
    assert_eq!(lines(&mut vm), rolled);
    assert_eq!(lines(&mut loaded), rolled);
}

#[test]
fn a_playtest_finds_what_one_roll_leads_to() {
    let scene = "## start\n@random love = 1..100\n@random local.other = 1..6\nHi {{local.other}}.\n\
                 @call #check(roll=love) -> met\n@if met\n@ending lucky\n@endif\n@ending plain\n\n\
                 ## check\n@random local.again = 1..3\n@return local.roll == 73 && local.again == 2\n";
    let runner = PlaytestRunner::new(story(scene));
    let report = runner.sweep();
    assert!(report.passed() && report.complete, "{report:#?}");
    let lucky = &report.endings[0];
    assert_eq!(lucky.rolls, [73, 1, 2]);
    assert_eq!(report.endings[1].rolls, [0; 0]);
    let played = runner.route(&[], &[], &lucky.rolls);
    assert_eq!(played.ending.unwrap().id, "lucky");
    assert_eq!(played.rolls, [73, 1, 2]);
    let played = runner.route(&[], &[], &[200, 1, 1, 4]);
    assert_eq!(played.ending.unwrap().id, "plain");
    assert_eq!(
        played.notices,
        [
            "scenes/main.scene.md:2:1: 200 is not between 1 and 100",
            "the story ended with 1 results for `@random` left",
        ]
    );

    // Too many results: the ends are tried, and it says so.
    let scene = "@random love = 0..1000000\n@if love == 1000000\n@ending top\n@endif\n\
                 @if love == 7\n@ending seven\n@endif\n@ending other\n";
    let report = PlaytestRunner::new(story(scene)).sweep();
    let reached: Vec<_> = report.endings.iter().map(|ending| ending.reached).collect();
    assert_eq!(reached, [true, false, true]);
    assert!(!report.complete);
    assert!(report.notices[0].contains("only 100 of the numbers from 0 to 1000000"));
}

#[test]
fn a_roll_that_repeats_ends_in_a_sweep() {
    let scene = "## start\n@random love = 1..6\nRolled.\n@if love == 6\n@ending out\n@endif\n@jump #start\n";
    let report = PlaytestRunner::new(story(scene)).sweep();
    assert!(report.passed() && report.complete);
    assert_eq!(report.endings[0].rolls, [6]);
    let around = story("## start\n@random love = 1..6\nRolled.\n@jump #start\n");
    let report = PlaytestRunner::new(around).sweep();
    assert_eq!(report.diagnostics[0].code, Code::InfiniteLoop);
}

/// What is asked for only after coming back still tells ways apart, and what is
/// not does not.
#[test]
fn a_sweep_sees_through_calls() {
    let mut scene = "## start\n".to_owned();
    for _ in 0..14 {
        scene += "@call #ask -> local.said\n@if local.said\n@set love += 1\n@endif\n";
    }
    scene += "@if love == 14\n@ending all\n@endif\n@ending some\n\n\
              ## ask\n@local plain = love\nAsk {{local.plain}}.\n@choice\n- Yes -> @return true\n- No -> @return false\n";
    let report = PlaytestRunner::new(story(&scene)).sweep();
    assert!(report.passed() && report.complete);
    assert!(report.states < 200, "{}", report.states);
}

#[test]
fn a_menu_can_run_out_of_time() {
    let scene = "@choice timeout=5s default=2\n- a -> @set love = 1\n- b [disabled_if: met] -> @set love = 2\n";
    let (mut vm, _) = started(scene);
    let limit = |vm: &Vm| match &vm.view().beat {
        Beat::Choice(choice) => choice.limit,
        beat => panic!("{beat:?}"),
    };
    let view = LimitView {
        timeout_ms: 5000,
        default: 1,
    };
    assert_eq!(limit(&vm), Some(view));
    // Taking it is choosing it.
    vm.choose(1).unwrap();
    assert_eq!(vm.decisions(), [Decision::Choice(1)]);
    // What cannot be chosen does not happen by itself.
    let (vm, _) = started(&format!("@set met = true\n{scene}"));
    assert_eq!(limit(&vm).unwrap().default, 0);
}

fn dressed(scene: &str) -> MemorySource {
    let manifest = crate::MANIFEST.replace(
        "\"entry_scene\"",
        "\"audio\": { \"auto_voice\": true }, \"entry_scene\"",
    );
    source(scene)
        .with("kuroko.json", &manifest)
        .with(
            "characters/rin.yaml",
            format!(
                "{}face: \"assets/chars/face_{{expression}}.png\"\n",
                crate::RIN
            ),
        )
        .with(
            "characters/sora.yaml",
            format!("{}face: {{ x: 0.5, y: 0.2, size: 0.25 }}\n", crate::SORA),
        )
        .with_asset("assets/chars/face_normal.png")
        .with_asset("assets/audio/voice/main/one.ogg")
        .with_asset("assets/audio/voice/main/two.ogg")
        .with_asset("assets/audio/voice/ja/main/one.ogg")
        .with_asset("assets/audio/voice/own.ogg")
}

#[test]
fn lines_find_their_voices_and_faces() {
    let scene = "<!-- @id one -->\n**Rin**: One.\n\n<!-- @id two -->\n**Sora** (calm, voice=own): Two.\n\n\
                 <!-- @id three -->\n**Rin** (shy): Three.\n\n@choice\n- On -> @set love = 1\n\n\
                 <!-- @id four -->\nFour.\n";
    let translation =
        r#"{ "language": "ja", "beats": { "one": { "source": "One.", "text": "一。" } } }"#;
    let manifest_source = dressed(scene).with("locales/ja.json", translation);
    let story: Arc<Story> = story_of(&manifest_source);
    let mut vm = Vm::new(story, PersistentStore::default());
    let ahead = vm.upcoming_assets();
    for path in [
        "assets/chars/face_normal.png",
        "assets/audio/voice/main/one.ogg",
    ] {
        assert!(
            ahead.iter().any(|found| found == path),
            "{path} in {ahead:?}"
        );
    }
    vm.start().unwrap();
    let line = |vm: &Vm| match &vm.view().beat {
        Beat::Line(line) => line.clone(),
        beat => panic!("{beat:?}"),
    };
    let one = line(&vm);
    assert_eq!(one.voice.unwrap().key, "main/one");
    let face = one.face.unwrap();
    assert_eq!(
        (face.expression.as_str(), face.layers.as_slice()),
        ("normal", &["assets/chars/face_normal.png".to_owned()][..])
    );
    vm.step_advance().unwrap();
    let two = line(&vm);
    assert_eq!(
        two.voice.unwrap().key,
        "own",
        "the script's own comes first"
    );
    let face = two.face.unwrap();
    assert_eq!(face.layers, ["assets/chars/sora_calm.png"]);
    assert!(face.cut.is_some());
    vm.step_advance().unwrap();
    let three = line(&vm);
    assert!(three.voice.is_none());
    assert_eq!(
        three.face.unwrap().layers,
        [""; 0],
        "a placeholder stands in"
    );
    vm.step_advance().unwrap();
    let Beat::Choice(menu) = &vm.view().beat else {
        panic!("a menu")
    };
    // Who asked is still to be seen, as they were.
    assert_eq!(menu.face.as_ref().unwrap().expression, "shy");
    assert_eq!(menu.prompt.as_ref().unwrap().expression, None);
    vm.choose(0).unwrap();
    assert!(line(&vm).face.is_none());
}

#[test]
fn words_lead_to_the_glossary() {
    let scene = "The {b}old {term:shrine|shrine}{/b} of {{name}}.\n\nNo more.\n";
    let source = source(scene)
        .with(
            "glossary/shrine.md",
            "# The shrine\n\nAbove {i}town{/i}.\n\n{{name}} knows it, and {term:mill|the mill}.\n",
        )
        .with("glossary/mill.md", "# A mill\n\nTurns.\n");
    let mut vm = Vm::new(story_of(&source), PersistentStore::default());
    assert!(vm.glossary().is_empty());
    vm.start().unwrap();
    let Beat::Line(line) = &vm.view().beat else {
        panic!("a line")
    };
    let word = &line.runs[2];
    assert_eq!((word.term.as_deref(), word.bold), (Some("shrine"), true));
    // Only what a line showed is met.
    let met: Vec<_> = vm.glossary().into_iter().map(|entry| entry.title).collect();
    assert_eq!(met, ["The shrine"]);
    let entry = vm.term("shrine");
    assert_eq!(entry.paragraphs.len(), 2);
    assert!(entry.paragraphs[0][1].italic);
    assert_eq!(entry.paragraphs[1][1].term.as_deref(), Some("mill"));
    let missing = vm.term("nothing");
    assert_eq!(
        (missing.title.as_str(), missing.paragraphs.len()),
        ("nothing", 0)
    );
    // It stays met in other playthroughs.
    let profile = serde_json::to_string(vm.persistent()).unwrap();
    assert!(profile.contains("\"seen_terms\":[\"shrine\"]"), "{profile}");
}

#[test]
fn own_directives_do_what_they_stand_for() {
    let directives = "enter:\n  params: { who: null, to: 2 }\n  do:\n    - \"@show {who}\"\n    \
                      - \"@set love += {to}\"\n    - \"@wait 1s\"\n    - \"@call #greet(n={to}) -> love\"\n";
    let scene = "## start\n@enter who=rin\nGot {{love}}.\n@choice\n- a -> @set met = true\n\n@ending x\n\n\
                 ## greet\nHello {{local.n}}.\n@return local.n * 10\n";
    let source = source(scene).with("directives.yaml", directives);
    let story = story_of(&source);
    let mut vm = Vm::new(Arc::clone(&story), PersistentStore::default());
    vm.start().unwrap();
    assert!(matches!(vm.view().beat, Beat::Wait(_)));
    assert_eq!(vm.vars().get("love"), Some(&int(2)));
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "Hello 2.");
    let slot = save(&vm);
    vm.step_advance().unwrap();
    assert_eq!(text(&vm), "Got 20.");
    let mut loaded = Vm::new(story, PersistentStore::default());
    loaded.load(&slot).unwrap();
    loaded.step_advance().unwrap();
    assert_eq!(text(&loaded), "Got 20.");
}

/// What earlier versions wrote has none of the new fields.
#[test]
fn saves_of_before_calls_still_load() {
    let (vm, _) = started("## start\nOne.\n\nTwo.\n");
    let mut slot = serde_json::to_value(save(&vm)).unwrap();
    slot["format"] = json!(1);
    let beat = slot["beat"].as_object_mut().unwrap();
    assert!(beat.remove("dice").is_some());
    assert!(!beat.contains_key("calls") && !beat.contains_key("locals"));
    let slot: SaveSlot = serde_json::from_value(slot).unwrap();
    let mut loaded = Vm::new(Arc::clone(vm.story()), PersistentStore::default());
    loaded.load(&slot).unwrap();
    assert_eq!(text(&loaded), "One.");
    assert_eq!(loaded.vars().get("love"), Some(&Value::Int(0)));
}
