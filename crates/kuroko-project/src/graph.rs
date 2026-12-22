//! How the labels of every scene connect.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use kuroko_script::{
    ast::{Block, BlockKind, Choice, Directive, JumpTarget},
    format_expr, format_inlines,
};
use serde::{Deserialize, Serialize};

use crate::project::{Project, Scene};

/// A label of a scene.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId {
    /// The scene's id.
    pub scene: String,
    /// The label's id.
    pub label: String,
}

impl NodeId {
    /// The label `label` of `scene`.
    pub fn new(scene: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            scene: scene.into(),
            label: label.into(),
        }
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.scene, self.label)
    }
}

/// An `@ending` of a label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndingRef {
    /// The ending's id.
    pub id: String,
    /// Its title.
    pub title: Option<String>,
    /// 1-based line.
    pub line: u32,
}

/// A label as a node of the graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    /// The label.
    #[serde(flatten)]
    pub id: NodeId,
    /// Its display title.
    pub title: Option<String>,
    /// Project-relative path of its scene.
    pub file: String,
    /// 1-based line of its heading.
    pub line: u32,
    /// How many beats it has.
    pub beats: usize,
    /// The endings it can reach by itself.
    pub endings: Vec<EndingRef>,
    /// Whether some path leads to it from the entry.
    pub reachable: bool,
    /// Whether some path through it just stops: no jump, ending or next label.
    pub dead_end: bool,
}

/// Why the story moves along an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// `@jump`.
    Jump,
    /// The `@jump` of a choice's option.
    Choice,
    /// The label ends and the next one follows.
    Fallthrough,
}

/// A connection between labels.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Edge {
    /// Where it starts.
    pub from: NodeId,
    /// Where it leads.
    pub to: NodeId,
    /// Why the story moves along it.
    pub kind: EdgeKind,
    /// The text of the choice's option.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option: Option<String>,
    /// The conditions on the way, outermost first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<String>,
    /// 1-based line of the jump.
    pub line: u32,
    /// Whether the target does not exist.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dangling: bool,
}

/// The story as a graph of labels.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoryGraph {
    /// Where the story starts.
    pub entry: NodeId,
    /// Every label, by scene and then in source order.
    pub nodes: Vec<Node>,
    /// Every connection.
    pub edges: Vec<Edge>,
}

impl StoryGraph {
    /// Builds the graph of `project`.
    pub fn new(project: &Project) -> Self {
        let manifest = &project.manifest;
        let entry = NodeId::new(&manifest.entry_scene, &manifest.entry_label);
        let mut graph = Self {
            entry,
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        for scene in project.scenes() {
            graph.add_scene(scene);
        }
        let known: BTreeSet<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        for edge in &mut graph.edges {
            edge.dangling = !known.contains(&edge.to);
        }
        let mut reached = BTreeSet::new();
        let mut pending = vec![graph.entry.clone()];
        let mut targets: BTreeMap<&NodeId, Vec<&NodeId>> = BTreeMap::new();
        for edge in &graph.edges {
            targets.entry(&edge.from).or_default().push(&edge.to);
        }
        while let Some(id) = pending.pop() {
            if reached.insert(id.clone()) {
                pending.extend(
                    targets
                        .get(&id)
                        .into_iter()
                        .flatten()
                        .map(|id| (*id).clone()),
                );
            }
        }
        for node in &mut graph.nodes {
            node.reachable = reached.contains(&node.id);
        }
        graph
    }

    /// The node of a label.
    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == *id)
    }

    /// Every ending id with its first title, by id.
    pub fn endings(&self) -> BTreeMap<&str, Option<&str>> {
        let mut endings = BTreeMap::new();
        for ending in self.nodes.iter().flat_map(|node| &node.endings) {
            let title = endings.entry(ending.id.as_str()).or_insert(None);
            *title = title.or(ending.title.as_deref());
        }
        endings
    }

    fn add_scene(&mut self, scene: &Scene) {
        for (i, label) in scene.ast.labels.iter().enumerate() {
            let id = NodeId::new(&scene.id, &label.id);
            let mut flow = Flow {
                scene,
                from: &id,
                conditions: Vec::new(),
                edges: Vec::new(),
                endings: Vec::new(),
            };
            let falls_through = flow.walk(&label.body);
            let Flow {
                mut edges, endings, ..
            } = flow;
            let line = scene.line_col(label.span.start).0;
            let next = scene.ast.labels.get(i + 1).filter(|_| falls_through);
            if let Some(next) = next {
                edges.push(Edge {
                    from: id.clone(),
                    to: NodeId::new(&scene.id, &next.id),
                    kind: EdgeKind::Fallthrough,
                    option: None,
                    conditions: Vec::new(),
                    line: scene.line_col(next.span.start).0,
                    dangling: false,
                });
            }
            self.edges.append(&mut edges);
            self.nodes.push(Node {
                title: label.title.clone(),
                file: scene.file.clone(),
                line,
                beats: scene.beats()[i].beats.len(),
                endings,
                reachable: false,
                dead_end: falls_through && next.is_none(),
                id,
            });
        }
    }
}

/// Follows the control flow of one label.
struct Flow<'a> {
    scene: &'a Scene,
    from: &'a NodeId,
    conditions: Vec<String>,
    edges: Vec<Edge>,
    endings: Vec<EndingRef>,
}

impl Flow<'_> {
    /// Whether the story can get past `blocks`.
    fn walk(&mut self, blocks: &[Block]) -> bool {
        for block in blocks {
            let goes_on = match &block.kind {
                BlockKind::Directive(directive) => {
                    self.directive(directive, block.span.start, None)
                }
                BlockKind::Choice(choice) => self.choice(choice),
                BlockKind::If(block) => {
                    let mut goes_on = true;
                    let mut any = false;
                    for branch in &block.branches {
                        // An `@else` leaves no way around the branches.
                        goes_on = branch.condition.is_some();
                        let condition = branch.condition.as_ref().map(format_expr);
                        self.conditions
                            .push(condition.unwrap_or_else(|| "else".to_owned()));
                        any |= self.walk(&branch.body);
                        self.conditions.pop();
                    }
                    goes_on || any
                }
                _ => true,
            };
            if !goes_on {
                return false;
            }
        }
        true
    }

    fn choice(&mut self, choice: &Choice) -> bool {
        // A menu without any option to pick is skipped.
        let mut goes_on = choice
            .options
            .iter()
            .all(|option| option.condition.is_some() || option.disabled_if.is_some());
        for option in &choice.options {
            let text = format_inlines(&option.label);
            let hidden = option.condition.as_ref().map(format_expr);
            let disabled = option.disabled_if.as_ref();
            let disabled =
                disabled.map(|disabled| format!("!({})", format_expr(&disabled.condition)));
            let outer = self.conditions.len();
            self.conditions.extend(hidden.into_iter().chain(disabled));
            goes_on |= option
                .actions
                .iter()
                .all(|action| self.directive(&action.directive, action.span.start, Some(&text)));
            self.conditions.truncate(outer);
        }
        goes_on
    }

    fn directive(&mut self, directive: &Directive, at: usize, option: Option<&str>) -> bool {
        let line = self.scene.line_col(at).0;
        match directive {
            Directive::Jump(JumpTarget { scene, label }) => {
                self.edges.push(Edge {
                    from: self.from.clone(),
                    to: NodeId::new(scene.as_ref().unwrap_or(&self.from.scene), label),
                    kind: if option.is_some() {
                        EdgeKind::Choice
                    } else {
                        EdgeKind::Jump
                    },
                    option: option.map(str::to_owned),
                    conditions: self.conditions.clone(),
                    line,
                    dangling: false,
                });
                false
            }
            Directive::Ending { id, title } => {
                self.endings.push(EndingRef {
                    id: id.clone(),
                    title: title.clone(),
                    line,
                });
                false
            }
            Directive::Return => false,
            _ => true,
        }
    }
}
