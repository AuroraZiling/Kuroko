//! How the labels of every scene connect.

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt,
};

use kuroko_script::{
    ast::{Block, BlockKind, Choice, Directive, Inline, InlineKind, JumpTarget},
    format_directive, format_expr, format_inlines,
};
use serde::{Deserialize, Serialize};

use crate::{
    assets::AssetKind,
    project::{Project, Scene},
};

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

/// What is behind everyone, as the script puts it there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scenery {
    /// A background or an event picture.
    pub kind: AssetKind,
    /// The key scripts use.
    pub key: String,
    /// What it should show.
    pub description: Option<String>,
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
    /// Whether some path through it just stops: no jump, ending or next label,
    /// nor a call to go back to.
    pub dead_end: bool,
    /// Whether the story can come back from a `@call` of it.
    pub returns: bool,
    /// What is behind everyone when its first words are there, on the
    /// shortest path from the entry, whatever the conditions on it say. Where
    /// nothing is yet, the first picture it shows.
    #[serde(skip)]
    pub scenery: Option<Scenery>,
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
    /// `@call`: the story comes back once the label is over.
    Call,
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
    /// What the option sets on the way, as the script says it: `trust += 1`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<String>,
    /// 1-based line of the jump.
    pub line: u32,
    /// Whether the target does not exist.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dangling: bool,
    /// What the label has put behind everyone by then; `None` leaves what was
    /// there when it began.
    #[serde(skip)]
    pub scenery: Option<Scenery>,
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
        let mut shown = Vec::new();
        for scene in project.scenes() {
            graph.add_scene(scene, &mut shown);
        }
        let known: BTreeSet<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        for edge in &mut graph.edges {
            edge.dangling = !known.contains(&edge.to);
        }
        graph.follow();
        graph.carry_scenery(shown);
        graph
    }

    /// Finds out where the story gets to, and from where it comes back.
    fn follow(&mut self) {
        let known: BTreeMap<&NodeId, usize> =
            self.nodes.iter().map(|node| &node.id).zip(0..).collect();
        let mut ways: Vec<Vec<(usize, bool)>> = vec![Vec::new(); self.nodes.len()];
        let mut back = ways.clone();
        for edge in &self.edges {
            if let Some(&to) = known.get(&edge.to) {
                let (from, calls) = (known[&edge.from], edge.kind == EdgeKind::Call);
                ways[from].push((to, calls));
                back[to].push((from, calls));
            }
        }
        let reach = |starts: Vec<usize>, ways: &[Vec<(usize, bool)>], through_calls: bool| {
            let mut reached = vec![false; ways.len()];
            let mut pending = starts;
            while let Some(node) = pending.pop() {
                if !std::mem::replace(&mut reached[node], true) {
                    let next = ways[node].iter();
                    let next = next.filter(|(_, calls)| through_calls || !calls);
                    pending.extend(next.map(|(to, _)| *to));
                }
            }
            reached
        };
        let entry: Vec<_> = known.get(&self.entry).copied().into_iter().collect();
        let reachable = reach(entry.clone(), &ways, true);
        let outside = reach(entry, &ways, false);
        // A label comes back when the story gets from it to one that does.
        let returning = self.nodes.iter().zip(0..);
        let returning = returning.filter(|(node, _)| node.returns || node.dead_end);
        let returns = reach(returning.map(|(_, at)| at).collect(), &back, false);
        for (at, node) in self.nodes.iter_mut().enumerate() {
            node.reachable = reachable[at];
            node.returns = returns[at];
            // In a call, the end of the scene is the way back.
            node.dead_end &= outside[at] || !reachable[at];
        }
    }

    /// Gives every label that starts without a picture the one it is reached
    /// with: from the entry first, then from what nothing leads to.
    fn carry_scenery(&mut self, shown: Vec<Shown>) {
        let known: BTreeMap<&NodeId, usize> =
            self.nodes.iter().map(|node| &node.id).zip(0..).collect();
        let mut led_to = vec![false; self.nodes.len()];
        let mut ways: Vec<Vec<(usize, Option<&Scenery>)>> = vec![Vec::new(); self.nodes.len()];
        for edge in &self.edges {
            if let Some(&to) = known.get(&edge.to) {
                ways[known[&edge.from]].push((to, edge.scenery.as_ref()));
                led_to[to] = true;
            }
        }
        let entry = known.get(&self.entry).copied();
        let starts = (0..self.nodes.len()).filter(|node| !led_to[*node]);
        // What only leads around in a circle has no start.
        let starts = entry.into_iter().chain(starts).chain(0..self.nodes.len());
        let mut reached_with: Vec<Option<Option<Scenery>>> = vec![None; self.nodes.len()];
        for start in starts {
            let mut pending: VecDeque<(usize, Option<&Scenery>)> = [(start, None)].into();
            while let Some((node, there)) = pending.pop_front() {
                if reached_with[node].is_some() {
                    continue;
                }
                reached_with[node] = Some(there.cloned());
                pending.extend(ways[node].iter().map(|(to, new)| (*to, new.or(there))));
            }
        }
        let shown = shown.into_iter().zip(reached_with);
        for (node, (own, there)) in self.nodes.iter_mut().zip(shown) {
            let own_only = own.first.clone().filter(|_| !own.begun);
            let scenery = own.opening.or(own_only).or(there.flatten());
            node.scenery = scenery.or(own.first);
        }
    }

    /// The node of a label.
    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == *id)
    }

    /// The labels on every way from `first` to `last`, those two included, as
    /// long as the story does not go past `last`. The labels they call are not
    /// among them. Nothing when no way leads there.
    pub fn between(&self, first: &NodeId, last: &NodeId) -> BTreeSet<NodeId> {
        let follow = |start: &NodeId, stop: Option<&NodeId>, back: bool| {
            let mut reached = BTreeSet::new();
            let mut pending = vec![start.clone()];
            while let Some(node) = pending.pop() {
                let ends = Some(&node) == stop;
                if !reached.insert(node.clone()) || ends {
                    continue;
                }
                let edges = self.edges.iter();
                let edges = edges.filter(|edge| edge.kind != EdgeKind::Call && !edge.dangling);
                let next = edges.filter_map(|edge| {
                    let (from, to) = match back {
                        true => (&edge.to, &edge.from),
                        false => (&edge.from, &edge.to),
                    };
                    (*from == node).then(|| to.clone())
                });
                pending.extend(next);
            }
            reached
        };
        let there = follow(first, Some(last), false);
        if !there.contains(last) {
            return BTreeSet::new();
        }
        let back = follow(last, Some(first), true);
        there.intersection(&back).cloned().collect()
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

    /// Adds the labels of `scene`, and to `shown` what each shows by itself.
    fn add_scene(&mut self, scene: &Scene, shown: &mut Vec<Shown>) {
        for (i, label) in scene.ast.labels.iter().enumerate() {
            let id = NodeId::new(&scene.id, &label.id);
            let mut flow = Flow {
                scene,
                from: &id,
                conditions: Vec::new(),
                effects: Vec::new(),
                edges: Vec::new(),
                endings: Vec::new(),
                returns: false,
                scenery: None,
                shown: Shown::default(),
            };
            let falls_through = flow.walk(&label.body);
            let Flow {
                mut edges,
                endings,
                returns,
                scenery,
                shown: own,
                ..
            } = flow;
            shown.push(own);
            let line = scene.line_col(label.span.start).0;
            let next = scene.ast.labels.get(i + 1).filter(|_| falls_through);
            if let Some(next) = next {
                edges.push(Edge {
                    from: id.clone(),
                    to: NodeId::new(&scene.id, &next.id),
                    kind: EdgeKind::Fallthrough,
                    option: None,
                    conditions: Vec::new(),
                    effects: Vec::new(),
                    line: scene.line_col(next.span.start).0,
                    dangling: false,
                    scenery,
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
                returns,
                scenery: None,
                id,
            });
        }
    }
}

/// What a label puts behind everyone.
#[derive(Default)]
struct Shown {
    /// It has words, or a choice.
    begun: bool,
    /// What is there when its first words are.
    opening: Option<Scenery>,
    /// The first there is at all.
    first: Option<Scenery>,
}

/// Follows the control flow of one label.
struct Flow<'a> {
    scene: &'a Scene,
    from: &'a NodeId,
    conditions: Vec<String>,
    /// What the option that is followed has set so far.
    effects: Vec<String>,
    edges: Vec<Edge>,
    endings: Vec<EndingRef>,
    /// Whether there is a `@return`.
    returns: bool,
    /// What the label has put behind everyone so far.
    scenery: Option<Scenery>,
    shown: Shown,
}

impl Flow<'_> {
    /// Whether the story can get past `blocks`.
    fn walk(&mut self, blocks: &[Block]) -> bool {
        for block in blocks {
            let goes_on = match &block.kind {
                BlockKind::Directive(directive) => {
                    self.directive(directive, block.span.start, None)
                }
                BlockKind::Dialogue(line) => {
                    self.begin();
                    self.cues(&line.text);
                    true
                }
                BlockKind::Narration(text) => {
                    self.begin();
                    self.cues(text);
                    true
                }
                BlockKind::Choice(choice) => {
                    self.begin();
                    self.choice(choice)
                }
                BlockKind::If(block) => {
                    let mut goes_on = true;
                    let mut any = false;
                    let before = self.scenery.clone();
                    // It goes on as after the first branch that does.
                    let mut after = None;
                    for branch in &block.branches {
                        self.scenery.clone_from(&before);
                        // An `@else` leaves no way around the branches.
                        goes_on = branch.condition.is_some();
                        let condition = branch.condition.as_ref().map(format_expr);
                        self.conditions
                            .push(condition.unwrap_or_else(|| "else".to_owned()));
                        if self.walk(&branch.body) {
                            any = true;
                            after.get_or_insert_with(|| self.scenery.clone());
                        }
                        self.conditions.pop();
                    }
                    self.scenery = after.unwrap_or(before);
                    goes_on || any
                }
                BlockKind::Comment(_) | BlockKind::Invalid(_) => true,
            };
            if !goes_on {
                return false;
            }
        }
        true
    }

    fn begin(&mut self) {
        if !self.shown.begun {
            self.shown.begun = true;
            self.shown.opening.clone_from(&self.scenery);
        }
    }

    /// Takes note of what `directive` puts behind everyone.
    fn backdrop(&mut self, directive: &Directive) {
        let (kind, key, description) = match directive {
            Directive::Bg {
                key, description, ..
            } => (AssetKind::Bg, key, description),
            Directive::Cg {
                key, description, ..
            } => (AssetKind::Cg, key, description),
            _ => return,
        };
        let scenery = Scenery {
            kind,
            key: key.clone(),
            description: description.clone(),
        };
        self.shown.first.get_or_insert_with(|| scenery.clone());
        self.scenery = Some(scenery);
    }

    /// Follows the pictures that change among the words of a line.
    fn cues(&mut self, words: &[Inline]) {
        for inline in words {
            match &inline.kind {
                InlineKind::Do(actions) => {
                    let parts = actions.iter().flat_map(|action| action.directive.parts());
                    parts.for_each(|part| self.backdrop(part));
                }
                kind => self.cues(kind.children().unwrap_or_default()),
            }
        }
    }

    fn choice(&mut self, choice: &Choice) -> bool {
        // A menu without any option to pick is skipped.
        let mut goes_on = choice
            .options
            .iter()
            .all(|option| option.condition.is_some() || option.disabled_if.is_some());
        let before = self.scenery.clone();
        let mut after = None;
        for option in &choice.options {
            self.scenery.clone_from(&before);
            let text = format_inlines(&option.label);
            let hidden = option.condition.as_ref().map(format_expr);
            let disabled = option.disabled_if.as_ref();
            let disabled =
                disabled.map(|disabled| format!("!({})", format_expr(&disabled.condition)));
            let outer = self.conditions.len();
            self.conditions.extend(hidden.into_iter().chain(disabled));
            self.effects.clear();
            let passed = option
                .actions
                .iter()
                .all(|action| self.directive(&action.directive, action.span.start, Some(&text)));
            if passed {
                goes_on = true;
                after.get_or_insert_with(|| self.scenery.clone());
            }
            self.conditions.truncate(outer);
        }
        self.effects.clear();
        self.scenery = after.unwrap_or(before);
        goes_on
    }

    fn directive(&mut self, directive: &Directive, at: usize, option: Option<&str>) -> bool {
        let mut parts = directive.parts().iter();
        parts.all(|part| self.part(part, at, option))
    }

    fn lead(&mut self, target: &JumpTarget, kind: EdgeKind, line: u32, option: Option<&str>) {
        let scene = target.scene.as_ref().unwrap_or(&self.from.scene);
        self.edges.push(Edge {
            from: self.from.clone(),
            to: NodeId::new(scene, &target.label),
            kind,
            option: option.map(str::to_owned),
            conditions: self.conditions.clone(),
            effects: self.effects.clone(),
            line,
            dangling: false,
            scenery: self.scenery.clone(),
        });
    }

    /// Whether the story goes on after a built-in directive.
    fn part(&mut self, directive: &Directive, at: usize, option: Option<&str>) -> bool {
        let line = self.scene.line_col(at).0;
        match directive {
            Directive::Jump(target) => {
                let kind = match option {
                    Some(_) => EdgeKind::Choice,
                    None => EdgeKind::Jump,
                };
                self.lead(target, kind, line, option);
                false
            }
            Directive::CallLabel(call) => {
                self.lead(&call.target, EdgeKind::Call, line, option);
                true
            }
            Directive::Bg { .. } | Directive::Cg { .. } => {
                self.backdrop(directive);
                true
            }
            Directive::Set { .. } | Directive::Local { .. } | Directive::Random { .. }
                if option.is_some() =>
            {
                let set = format_directive(directive);
                let set = set.strip_prefix("@set ").unwrap_or(&set);
                self.effects.push(set.to_owned());
                true
            }
            Directive::Ending { id, title } => {
                self.endings.push(EndingRef {
                    id: id.clone(),
                    title: title.clone(),
                    line,
                });
                false
            }
            Directive::Return { .. } => {
                self.returns = true;
                false
            }
            _ => true,
        }
    }
}
