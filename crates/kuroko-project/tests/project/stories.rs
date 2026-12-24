//! Calls of labels, locals, chance, and a project's own directives.

use kuroko_project::{MemorySource, NodeId, StoryGraph};

use crate::{findings, load, report, source};

/// What is found in the scene `main`, without the file's name.
fn found(scene: &str) -> Vec<String> {
    let found = findings(&source(scene)).into_iter();
    found
        .map(|line| line.replace("scenes/main.scene.md:", ""))
        .collect()
}

#[test]
fn a_called_label_comes_back_and_is_no_dead_end() {
    let scene = "## start\n@call #shop(budget=2) -> affection.rin\n@call #aside\n@ending done\n\n\
                 ## shop\n@if met\n@return local.budget\n@endif\n@return 0\n\n\
                 ## aside\nBy the way.\n";
    assert_eq!(found(scene), [""; 0]);
    let graph = StoryGraph::new(&load(&source(scene)).project);
    let node = |label| graph.node(&NodeId::new("main", label)).unwrap();
    assert!(node("shop").returns && node("aside").returns && !node("start").returns);
    assert!(node("aside").reachable && !node("aside").dead_end);

    // Where the story also gets to it without a call, its end is one.
    let both = scene.replace("@ending done", "@jump #aside");
    assert_eq!(
        found(&both),
        ["KRK-W003 12:1 the story can stop at the end of `aside` without an ending"]
    );
}

#[test]
fn a_call_that_never_comes_back_is_told() {
    let scene = "## start\n@call #far\n@ending a\n\n## far\n@jump #further\n\n## further\n\
                 @call #near\n@ending b\n\n## near\n@jump #start\n";
    assert_eq!(
        found(scene),
        [
            "KRK-W003 2:1 the story never comes back from `#far`",
            "KRK-W003 9:1 the story never comes back from `#near`",
        ]
    );
    assert_eq!(
        found("@call #nowhere\n@call shop#start\n@return\n"),
        [
            "KRK-E003 1:1 the scene `main` has no label `nowhere`",
            "KRK-E003 2:1 there is no scene `shop`",
        ]
    );
}

#[test]
fn what_a_call_gives_fits_its_variable() {
    let scene = |bind: &str, shop: &str| {
        format!("## start\n@call #shop -> {bind}\n@ending done\n\n## shop\n{shop}\n")
    };
    assert_eq!(found(&scene("affection.rin", "@return 3")), [""; 0]);
    assert_eq!(found(&scene("mood", "@return 3")), [""; 0]);
    for (bind, shop, expected) in [
        (
            "met",
            "@return 3",
            "`met` is declared bool, but `#shop` returns int",
        ),
        ("met", "Hello.", "`#shop` returns nothing to store in `met`"),
        (
            "met",
            "@if met\n@return true\n@endif\nHello.",
            "not every way through `#shop` returns something to store in `met`",
        ),
        ("mett", "@return 3", "undeclared variable `mett`"),
    ] {
        let found = found(&scene(bind, shop));
        assert_eq!(found, [format!("KRK-E002 2:1 {expected}")], "{shop}");
    }
    // It is known through a jump, and from what the label itself was given.
    let far = "@call #shop(n=2) -> local.price\n@set met = local.price\n@ending done\n\n\
               ## shop\n@jump #till\n\n## till\n@return local.n * 1.5\n";
    let expected = "`met` is declared bool, but this is float";
    assert_eq!(found(far), [format!("KRK-E002 2:12 {expected}")]);
}

#[test]
fn locals_are_read_where_they_are_set() {
    let none = "has no value here, or not on every way";
    let scene = "## start\n@local n = 1\n@if met\n@local seen = true\n@endif\n\
                 {{local.n}} {{local.seen}}\n@call #sub(to=local.n)\n@set local.n += 1\n\
                 @jump #next\n\n\
                 ## sub\n{{local.to}} {{local.n}}\n@set local.other = 1\n@return\n\n\
                 ## next\n@set affection.rin = local.n\n@random local.roll = 1..6\n\
                 @if local.roll > 3 && local.rol > 1\n@endif\n@ending done\n";
    assert_eq!(
        found(scene),
        [
            format!("KRK-E002 6:13 `local.seen` {none}"),
            format!("KRK-E002 12:14 `local.n` {none}"),
            format!("KRK-E002 13:6 `local.other` {none}"),
            format!("KRK-E002 19:23 `local.rol` {none}"),
        ]
    );
    let help = report(&source(scene)).diagnostics.pop().unwrap().help;
    assert_eq!(help.as_deref(), Some("did you mean `local.roll`?"));

    // Two ways that give another type each: there is nothing to say.
    let either = "@if met\n@local v = 1\n@else\n@local v = \"a\"\n@endif\n\
                  @set affection.rin = local.v\n@ending done\n";
    assert_eq!(found(either), [""; 0]);
    let around = "## start\n@local n = 1\n@jump #loop\n\n## loop\n@set local.n *= 2\n\
                  Again {{local.n}}.\n@choice\n- on -> @jump #loop\n- out -> @ending done\n";
    assert!(found(around).iter().all(|found| !found.contains("local.")));
}

#[test]
fn ranges_are_whole_numbers() {
    let scene = "@random affection.rin = 1..6\n@random mood = affection.rin..10\n\
                 @random met = 1..6\n@random affection.rin = mood..6\n\
                 @random affection.rin = 6..1\n@random luck = 1..2\n@ending done\n";
    assert_eq!(
        found(scene),
        [
            "KRK-E002 3:9 `met` is declared bool, but this is a whole number",
            "KRK-E002 4:25 a range has whole numbers at its ends, this is float",
            "KRK-E002 5:9 nothing is between 6 and 1: the lower one comes first",
            "KRK-E002 6:9 undeclared variable `luck`",
        ]
    );
}

#[test]
fn the_name_local_is_taken() {
    let manifest = crate::MANIFEST.replace("\"met\"", "\"local.met\"");
    let source = source("@ending done\n").with("kuroko.json", &manifest);
    let found = findings(&source).concat();
    assert!(found.contains("give `local.met` another name"), "{found}");
}

fn with_directives(scene: &str, directives: &str) -> MemorySource {
    source(scene).with("directives.yaml", directives)
}

#[test]
fn a_project_names_directives_of_its_own() {
    let directives = "arrive:\n  description: Someone comes in.\n  params:\n    who: null\n    \
                      volume: 0.5\n  do:\n    - \"@show {who} enter=fade\"\n    \
                      - '@se door volume={volume}'\n    - \"@call #greet\"\n    - \"@wait 1s\"\n";
    let scene = "## start\nHello.\n@arrive who=rin\n@arrive who=ran\nBye.\n@ending done\n\n\
                 ## greet\n@return\n";
    let source = with_directives(scene, directives);
    let report = report(&source);
    let found: Vec<_> = report.diagnostics.iter().map(crate::line).collect();
    assert_eq!(
        found,
        [
            "KRK-W001 scenes/main.scene.md:3:1 no file for the se `door`; a placeholder stands in",
            "KRK-E004 scenes/main.scene.md:4:1 there is no character `ran`",
        ]
    );
    let greet = report.graph.node(&NodeId::new("main", "greet")).unwrap();
    assert!(greet.reachable);
    // The pause in it is a beat; the numbers go on after it.
    let project = load(&source).project;
    let beats = &project.scene("main").unwrap().beats()[0].beats;
    assert_eq!(beats.len(), 4);
}

#[test]
fn mistakes_in_a_definition_are_told_where_they_are() {
    let directives = "wait:\n  do: [\"@fx blur\"]\npulse:\n  params: { strength: 7 }\n  do:\n    \
                      - \"@se beat volume={strength}\"\n    - \"@pulse\"\n";
    let source = with_directives("@pulse\n@ending done\n", directives);
    assert_eq!(
        findings(&source),
        [
            "KRK-E001 directives.yaml:1:1 `@wait` is a directive every game has",
            "KRK-E001 directives.yaml:6:8 in `@pulse`: `volume` is between 0 and 1",
            "KRK-E001 directives.yaml:7:8 in `@pulse`: `@pulse` is not a directive every game has",
            "KRK-E001 scenes/main.scene.md:1:1 in `@pulse`: `volume` is between 0 and 1",
        ]
    );
    let broken = with_directives("@ending done\n", "pulse:\n  lines: []\n");
    let found = findings(&broken).concat();
    assert!(found.contains("KRK-E001 directives.yaml:2"), "{found}");
    assert_eq!(findings(&with_directives("@ending done\n", "")), [""; 0]);
}

#[test]
fn fonts_and_glossary_entries_are_known() {
    let scene = "A {font=letter}note{/font} from the {term:shrine|old shrine}, \
                 {b}{font=leter}not{/font}{/b} the {term:mill|mill}.\n@ending done\n";
    let theme = r#"{ "typography": { "fonts": { "letter": "serif", "hand": "Hand.ttf" } } }"#;
    let source = source(scene)
        .with("theme.json", theme)
        .with(
            "glossary/shrine.md",
            "# Old shrine\n\nAbove the {b}town{/b}.\n\nSee {term:mil|the mill}{w}.\n",
        )
        .with("glossary/hill.md", "---\ntitle: The hill\n---\n");
    assert_eq!(
        findings(&source),
        [
            "KRK-W001 glossary/hill.md:1:1 the entry `hill` says nothing yet",
            "KRK-E001 glossary/shrine.md:1:1 an entry is read at once: it has no pauses and no staging",
            "KRK-E004 glossary/shrine.md:1:1 the glossary has no entry `mil`",
            "KRK-E004 scenes/main.scene.md:1:66 the theme has no font `leter`",
            "KRK-E004 scenes/main.scene.md:1:97 the glossary has no entry `mill`",
            "KRK-W001 theme.json:1:58 no file for the font `Hand.ttf`; the system's stands in",
        ]
    );
    let project = load(&source).project;
    let entry = project.term("shrine").unwrap();
    assert_eq!(entry.title, "Old shrine");
    assert_eq!(project.term("hill").unwrap().title, "The hill");
    assert!(!project.look().fonts.contains_key("hand"));
}

#[test]
fn faces_are_pictures_or_a_part_of_the_sprite() {
    let card = |face: &str| format!("{}face: {face}\n", crate::RIN);
    let with = |face: &str| {
        let source = source("@ending done\n");
        source.with("characters/rin.yaml", card(face))
    };
    let cut = with("{ x: 0.5, y: 0.15, size: 0.3 }");
    assert_eq!(findings(&cut), [""; 0]);
    let project = load(&cut).project;
    let face = project.face("rin", "normal", Default::default()).unwrap();
    assert_eq!(face.layers, ["assets/chars/rin_normal.png"]);
    assert!(face.cut.is_some_and(|cut| cut.size == 0.3));

    let own = with("\"assets/chars/face/rin_{expression}.png\"");
    let report = report(&own);
    let expected = ["assets/chars/face/rin_normal.png"];
    assert_eq!(report.unresolved[0].expected, expected);
    assert_eq!(report.unresolved[0].key, "rin/normal");
    let there = own.with_asset(expected[0]);
    assert_eq!(findings(&there), [""; 0]);
    for wrong in ["{ x: 0.5, y: 2, size: 0.3 }", "\"assets/{outfit}.png\""] {
        let found = findings(&with(wrong)).concat();
        assert!(found.contains("KRK-E001 characters/rin.yaml:"), "{found}");
    }
}

#[test]
fn voices_are_found_by_the_id_of_their_line() {
    let manifest = crate::MANIFEST.replace(
        "\"entry_scene\"",
        "\"audio\": { \"auto_voice\": true }, \"entry_scene\"",
    );
    let scene = "<!-- @id a1 -->\n**Rin**: One.\n\n<!-- @id a2 -->\n**Rin**: Two.\n\n\
                 <!-- @id a3 -->\nThree.\n\n<!-- @id a4 -->\n**Rin** (voice=own): Four.\n\n\
                 **Rin**: Five.\n\n@ending done\n";
    let folder = "assets/audio/voice";
    let source = source(scene)
        .with("kuroko.json", &manifest)
        .with(
            "characters/rin.yaml",
            format!("{}voiced: true\n", crate::RIN),
        )
        .with_asset(format!("{folder}/own.ogg"))
        .with_asset(format!("{folder}/main/a1.ogg"))
        .with_asset(format!("{folder}/main/a3.ogg"))
        .with_asset(format!("{folder}/main/a9.ogg"));
    let report = report(&source);
    let found: Vec<_> = report.diagnostics.iter().map(crate::line).collect();
    assert_eq!(
        found,
        [
            "KRK-W001 kuroko.json:6:14 no line finds these voices in assets/audio/voice/main/: `a9`",
            "KRK-W001 scenes/main.scene.md:5:10 no file for the voice `main/a2`; a placeholder stands in (Two.)",
            "KRK-W001 scenes/main.scene.md:13:10 a line here has no id, so no voice can be named after it",
        ]
    );
    assert_eq!(
        report.unresolved[0].expected,
        ["assets/audio/voice/main/a2.ogg"]
    );
    assert!(report.files.contains_key("assets/audio/voice/main/a3.ogg"));
    let project = load(&source).project;
    assert_eq!(
        project.auto_voice("main", "a1", Some("ja")).as_deref(),
        Some("main/a1")
    );
    assert_eq!(project.auto_voice("main", "a2", None), None);
}
