use kuroko_project::{EdgeKind, NodeId, StoryGraph};

use crate::{load, source};

fn graph(scene: &str) -> StoryGraph {
    StoryGraph::new(&load(&source(scene)).project)
}

/// `from -kind-> to` of every edge of the scene `main`.
fn edges(graph: &StoryGraph) -> Vec<String> {
    let kind = |kind| match kind {
        EdgeKind::Jump => "jump",
        EdgeKind::Choice => "choice",
        EdgeKind::Fallthrough => "next",
        EdgeKind::Call => "call",
    };
    let edge =
        |e: &kuroko_project::Edge| format!("{} {} {}", e.from.label, kind(e.kind), e.to.label);
    graph.edges.iter().map(edge).collect()
}

#[test]
fn choices_conditions_and_endings() {
    let graph = graph(
        "## start\n@choice\n- Stay [if: affection.rin > 0] -> @set met = true; @jump #stay\n- Go [disabled_if: met, hint: \"no\"] -> @jump #go\n- Wait\\nhere -> @set met = true\n\n## stay\n@if met\n@ending good \"Good\"\n@else\n@jump #go\n@endif\nNever.\n\n## go\n@ending bad \"Bad\"\n",
    );
    assert_eq!(
        edges(&graph),
        [
            "start choice stay",
            "start choice go",
            "start next stay",
            "stay jump go"
        ]
    );
    let stay = &graph.edges[0];
    assert_eq!(stay.option.as_deref(), Some("Stay"));
    assert_eq!(stay.conditions, ["affection.rin > 0"]);
    assert_eq!(stay.effects, ["met = true"]);
    assert_eq!(graph.edges[1].conditions, ["!(met)"]);
    assert_eq!(graph.edges[3].conditions, ["else"]);
    let endings: Vec<_> = graph.endings().into_iter().collect();
    assert_eq!(endings, [("bad", Some("Bad")), ("good", Some("Good"))]);
    assert!(
        graph
            .nodes
            .iter()
            .all(|node| node.reachable && !node.dead_end)
    );
}

#[test]
fn text_after_every_option_jumped_is_not_followed() {
    let graph = graph(
        "## start\n@choice\n- a -> @jump #a\n- b -> @jump #a\n\n@jump #b\n\n## a\n@ending x\n\n## b\n@return\n",
    );
    assert_eq!(edges(&graph), ["start choice a", "start choice a"]);
    assert!(!graph.node(&NodeId::new("main", "b")).unwrap().reachable);
}

#[test]
fn a_menu_that_may_be_empty_can_be_passed() {
    let graph = graph("## start\n@choice\n- a [if: met] -> @jump #a\n\n## a\n@ending x\n");
    assert_eq!(edges(&graph), ["start choice a", "start next a"]);
}

#[test]
fn dangling_and_cross_scene_edges() {
    let source = source("## start\n@if met\n@jump gone#x\n@endif\n@jump two#start\n")
        .with("scenes/two.scene.md", "Text.\n\n@return\n");
    let graph = StoryGraph::new(&load(&source).project);
    assert!(graph.edges[0].dangling && !graph.edges[1].dangling);
    assert!(graph.node(&NodeId::new("two", "start")).unwrap().reachable);
}

/// `label: picture` of every label of the scene `main`.
fn scenery(scene: &str) -> Vec<String> {
    let nodes = graph(scene).nodes.into_iter();
    nodes
        .map(|node| {
            let picture = node
                .scenery
                .map(|there| format!("{} {}", there.kind.as_str(), there.key));
            format!("{}: {}", node.id.label, picture.unwrap_or_default())
        })
        .collect()
}

#[test]
fn a_label_begins_with_what_is_there() {
    // Its own picture; the one it is reached with; a line later it is another.
    assert_eq!(
        scenery(
            "## start\n@bg hill \"The hill\"\nOne.\n\n@bg sea\nTwo.\n\n## next\nThree.\n\n@cg pier\nFour.\n\n@jump #last\n\n## last\nFive.\n\n@ending x\n"
        ),
        ["start: bg hill", "next: bg sea", "last: cg pier"]
    );
    // Nothing yet: the first there is. Nothing at all: nothing.
    assert_eq!(
        scenery("## start\nOne.\n\n@bg hill\nTwo.\n\n@ending x\n\n## lost\nThree.\n"),
        ["start: bg hill", "lost: "]
    );
    // Without a word it is what it shows, not what was there.
    assert_eq!(
        scenery("## start\n@bg hill\nOne.\n\n## b\n@bg sea\n@jump #c\n\n## c\nTwo.\n"),
        ["start: bg hill", "b: bg sea", "c: bg sea"]
    );
    let graph = graph("## start\n@bg hill \"The hill\"\nOne.\n");
    let there = graph.nodes[0].scenery.as_ref().expect("a picture");
    assert_eq!(there.description.as_deref(), Some("The hill"));
}

#[test]
fn a_picture_is_followed_along_the_ways_of_the_story() {
    // Each option takes its own along, and so does a branch.
    assert_eq!(
        scenery(
            "## start\n@bg hill\nOne.\n\n@if met\n@bg sea\n@jump #a\n@endif\n\n@choice\n- B -> @jump #b\n- C -> @jump #c\n\n## a\nTwo.\n\n@jump #c\n\n## b\n{do: @bg night}Three.\n\n@jump #d\n\n## c\nFour.\n\n@ending x\n\n## d\nFive.\n\n@ending y\n"
        ),
        [
            "start: bg hill",
            "a: bg sea",
            "b: bg hill",
            "c: bg hill",
            "d: bg night"
        ]
    );
    // After an `@if` it goes on as after the first branch that does.
    assert_eq!(
        scenery(
            "## start\n@if met\n@bg sea\n@jump #b\n@elif affection.rin > 0\n@bg night\n@else\n@bg hill\n@endif\nOne.\n\n## b\nTwo.\n"
        ),
        ["start: bg night", "b: bg sea"]
    );
    // What nothing leads to is followed too, and a circle ends.
    assert_eq!(
        scenery(
            "## start\n@return\n\n## x\n@bg hill\nOne.\n\n@jump #y\n\n## y\nTwo.\n\n@jump #x\n\n## p\nThree.\n\n@jump #q\n\n## q\n@bg sea\nFour.\n\n@jump #p\n"
        ),
        ["start: ", "x: bg hill", "y: bg hill", "p: ", "q: bg sea"]
    );
}
