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
