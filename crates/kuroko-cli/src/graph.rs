//! `kuroko graph`.

use std::path::Path;

use crate::output::{Outcome, Output};
use kuroko_project::{EdgeKind, StoryGraph};
use kuroko_tools::{Game, report::Graph};

pub(crate) fn run(output: &Output, dir: &Path) -> anyhow::Result<Outcome> {
    let report = Graph::of(&Game::open(dir)?);
    output.result(&report, |report| describe(&report.graph))?;
    Ok(Outcome::of(report.ok))
}

fn describe(graph: &StoryGraph) -> String {
    let mut text = String::new();
    for node in &graph.nodes {
        let start = if node.id == graph.entry {
            " (start)"
        } else {
            ""
        };
        let lost = if node.reachable { "" } else { " (unreachable)" };
        let title = node
            .title
            .as_deref()
            .map(|title| format!(" {title}"))
            .unwrap_or_default();
        text.push_str(&format!(
            "{}{title}{start}{lost}, {} beats\n",
            node.id, node.beats
        ));
        for edge in graph.edges.iter().filter(|edge| edge.from == node.id) {
            let how = match (&edge.option, edge.kind) {
                (Some(option), EdgeKind::Call) => format!(" and back by \"{option}\""),
                (Some(option), _) => format!(" by \"{option}\""),
                (None, EdgeKind::Call) => " and back".to_owned(),
                (None, EdgeKind::Fallthrough) => " by reading on".to_owned(),
                (None, _) => String::new(),
            };
            let when = match edge.conditions.is_empty() {
                true => String::new(),
                false => format!(" if {}", edge.conditions.join(" && ")),
            };
            let lost = if edge.dangling {
                " (does not exist)"
            } else {
                ""
            };
            text.push_str(&format!("  -> {}{how}{when}{lost}\n", edge.to));
        }
        for ending in &node.endings {
            let title = ending.title.as_deref().unwrap_or("untitled");
            text.push_str(&format!("  ending {}: {title}\n", ending.id));
        }
    }
    text
}
