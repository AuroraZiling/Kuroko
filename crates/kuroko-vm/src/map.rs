//! The map of the story that players have: the parts they have read, the ways
//! between them, and how much there still is.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use kuroko_project::{AssetKind, EdgeKind, FlowchartView, Layout, Node, NodeId, Spacing};
use serde::Serialize;

use crate::{
    error::VmError,
    save::{LoadOutcome, SaveSlot},
    vm::Vm,
};

/// How big a card is, and what is free around it, in points: a picture as wide
/// as the stage, and two lines of text.
const SPACING: Spacing = Spacing {
    card: (208.0, 176.0),
    beside: 72.0,
    below: 24.0,
    passing: 16.0,
    apart: 64.0,
    lane: 10.0,
};

/// The map of the story, as far as the player may see it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoryMap {
    /// The parts, from the start of the story on.
    pub parts: Vec<MapPart>,
    /// The ways between them.
    pub ways: Vec<MapWay>,
    /// How big the card of a part is, in points.
    pub card: (f64, f64),
    /// How much room all of it takes.
    pub size: (f64, f64),
    /// How many parts the player has read.
    pub seen: usize,
    /// How many there are.
    pub count: usize,
    /// How many endings the player has reached.
    pub endings_seen: usize,
    /// How many there are.
    pub endings: usize,
}

/// A label on the map. Of one not read yet nothing is told.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct MapPart {
    /// `scene#label`, for [`Vm::revisit`]. `None` for one not read yet.
    pub id: Option<String>,
    /// Its title, or else that of its scene.
    pub title: Option<String>,
    /// The title of its scene, where it has one of its own.
    pub scene: Option<String>,
    /// What it began with at the last visit.
    pub said: Option<String>,
    /// What was behind everyone then.
    pub picture: Option<MapPicture>,
    /// Its endings. One not reached yet has no title.
    pub endings: Vec<MapEnding>,
    /// How many ways lead from here to parts not read yet.
    pub open: usize,
    /// Whether it is known what it was like at the last visit, to go back there.
    pub revisit: bool,
    /// Whether the story is here now.
    pub here: bool,
    /// Its left edge.
    pub x: f64,
    /// Its top edge.
    pub y: f64,
}

/// A picture of the stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapPicture {
    /// The file.
    pub path: Option<String>,
    /// What it shows.
    pub description: Option<String>,
}

/// An ending of a part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MapEnding {
    /// Its title, once the player has reached it.
    pub title: Option<String>,
    /// Whether they have.
    pub reached: bool,
}

/// A way from one part to another.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapWay {
    /// Where it starts: a place in [`StoryMap::parts`].
    pub from: usize,
    /// Where it leads.
    pub to: usize,
    /// Whether the story comes back.
    pub call: bool,
    /// Where it passes the columns between the two.
    pub over: Vec<(f64, f64)>,
}

/// What the map is made from: the labels it can show, and the ways between
/// them past those it leaves out.
struct Shape<'a> {
    nodes: Vec<&'a Node>,
    /// By the place of the node: where each way leads, and whether it is a call.
    next: Vec<BTreeMap<usize, bool>>,
    /// Where the story starts.
    entry: Option<usize>,
}

impl<'a> Shape<'a> {
    fn new(vm: &'a Vm) -> Self {
        let graph = &vm.story.graph;
        let flowchart = &vm.story.project.manifest.flowchart;
        // One without anything to read only says where to go on.
        let kept = |node: &&Node| {
            let says = node.beats > 0 || !node.endings.is_empty();
            node.reachable && says && !flowchart.hides(&node.id)
        };
        let nodes: Vec<&Node> = graph.nodes.iter().filter(kept).collect();
        let place: HashMap<&NodeId, usize> = nodes.iter().map(|node| &node.id).zip(0..).collect();
        let mut ways: HashMap<&NodeId, Vec<(&NodeId, bool)>> = HashMap::new();
        for edge in graph.edges.iter().filter(|edge| !edge.dangling) {
            let call = edge.kind == EdgeKind::Call;
            ways.entry(&edge.from).or_default().push((&edge.to, call));
        }
        // Past those that are left out to those that are not.
        let lead = |from: &NodeId| {
            let mut found: BTreeMap<usize, bool> = BTreeMap::new();
            let mut passed = BTreeSet::new();
            let mut pending = vec![(from, false)];
            while let Some((node, called)) = pending.pop() {
                for &(to, call) in ways.get(node).into_iter().flatten() {
                    let call = called || call;
                    match place.get(to) {
                        // A way that does not come back counts more.
                        Some(&to) => _ = found.entry(to).and_modify(|c| *c &= call).or_insert(call),
                        None if passed.insert((to, call)) => pending.push((to, call)),
                        None => {}
                    }
                }
            }
            found
        };
        let next = nodes.iter().enumerate().map(|(at, node)| {
            let mut next = lead(&node.id);
            next.remove(&at);
            next
        });
        let next = next.collect();
        let first = place.get(&graph.entry).copied();
        let entry = first.or_else(|| lead(&graph.entry).into_keys().next());
        Self { nodes, next, entry }
    }
}

impl Vm {
    /// The map of the story as the player may see it, in their language.
    /// `None` in a game without one.
    pub fn story_map(&self) -> Option<StoryMap> {
        let show = self.story.project.manifest.flowchart.show;
        if show == FlowchartView::Off {
            return None;
        }
        let shape = Shape::new(self);
        let seen = self.labels_seen();
        let reached = |id: &String| self.persistent.endings.contains(id);
        let known = |node: &Node| {
            seen.contains(&node.id) || node.endings.iter().any(|ending| reached(&ending.id))
        };
        let known: Vec<bool> = shape.nodes.iter().map(|node| known(node)).collect();
        let shown: Vec<usize> = (0..known.len())
            .filter(|node| show == FlowchartView::Full || known[*node])
            .collect();
        let place: HashMap<usize, usize> = shown.iter().copied().zip(0..).collect();
        let mut ways = Vec::new();
        for (from, node) in shown.iter().enumerate() {
            for (to, call) in &shape.next[*node] {
                if let Some(&to) = place.get(to) {
                    ways.push((from, to, *call));
                }
            }
        }
        let links: Vec<_> = ways.iter().map(|(from, to, _)| (*from, *to)).collect();
        let entry = shape.entry.and_then(|entry| place.get(&entry).copied());
        let laid = Layout::new(SPACING, &vec![true; shown.len()], entry, &links);

        let visits: HashMap<NodeId, &SaveSlot> = self.persistent.visits.labels().collect();
        let here = self.here();
        let mut parts: Vec<(usize, MapPart)> = Vec::with_capacity(shown.len());
        for (i, &at) in shown.iter().enumerate() {
            let node = shape.nodes[at];
            let part = match known[at] {
                true => MapPart {
                    open: shape.next[at].keys().filter(|to| !known[**to]).count(),
                    here: here.as_ref() == Some(&node.id),
                    ..self.part(node, visits.get(&node.id).copied())
                },
                false => MapPart::default(),
            };
            let (x, y) = laid.at[i];
            parts.push((i, MapPart { x, y, ..part }));
        }
        // Whoever has it read to them goes from the start on.
        parts.sort_by(|(_, a), (_, b)| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
        let mut moved = vec![0; parts.len()];
        for (now, (before, _)) in parts.iter().enumerate() {
            moved[*before] = now;
        }
        let ways = ways.into_iter().map(|(from, to, call)| MapWay {
            from: moved[from],
            to: moved[to],
            call,
            over: laid.over.get(&(from, to)).cloned().unwrap_or_default(),
        });
        let ways: Vec<_> = ways.collect();
        let parts: Vec<_> = parts.into_iter().map(|(_, part)| part).collect();
        let farthest = |edge: fn(&MapPart) -> f64, size: f64| {
            parts
                .iter()
                .map(|part| edge(part) + size)
                .fold(0.0, f64::max)
        };
        let endings = shape.nodes.iter().flat_map(|node| &node.endings);
        let endings: BTreeSet<&String> = endings.map(|ending| &ending.id).collect();
        Some(StoryMap {
            card: SPACING.card,
            size: (
                farthest(|part| part.x, SPACING.card.0),
                farthest(|part| part.y, SPACING.card.1),
            ),
            seen: known.iter().filter(|known| **known).count(),
            count: known.len(),
            endings_seen: endings.iter().filter(|id| reached(id)).count(),
            endings: endings.len(),
            parts,
            ways,
        })
    }

    /// Goes back to the last visit to `part`, a [`MapPart::id`], as if a save
    /// made there was loaded.
    pub fn revisit(&mut self, part: &str) -> Result<LoadOutcome, VmError> {
        let label = part.split_once('#');
        let visit = label.and_then(|(scene, label)| self.visit(&NodeId::new(scene, label)));
        let visit = visit.ok_or_else(|| VmError::UnknownAnchor(part.to_owned()))?;
        self.load(&visit)
    }

    /// The label the story is in.
    fn here(&self) -> Option<NodeId> {
        let anchor = self.anchor()?;
        Some(NodeId::new(anchor.scene, anchor.label))
    }

    /// The labels of which the player has read something.
    fn labels_seen(&self) -> BTreeSet<NodeId> {
        let visits = self.persistent.visits.labels().map(|(label, _)| label);
        let mut seen: BTreeSet<NodeId> = visits.chain(self.here()).collect();
        for beat in &self.story.program.beats {
            let scene = &self.story.program.scenes[beat.scene];
            let label = NodeId::new(scene, &beat.label);
            let known = |key: &String| self.persistent.seen_beats.contains(key);
            if !seen.contains(&label) && self.story.profile_keys(beat.op).any(|key| known(&key)) {
                seen.insert(label);
            }
        }
        seen
    }

    /// What the script has behind everyone in a label.
    pub(crate) fn scenery(&self, node: &Node) -> Option<MapPicture> {
        let there = node.scenery.as_ref()?;
        let path = self.story.project.asset(there.kind, &there.key);
        Some(MapPicture {
            path: path.map(str::to_owned),
            description: there.description.clone(),
        })
    }

    /// What a label the player has read says of itself.
    fn part(&self, node: &Node, visit: Option<&SaveSlot>) -> MapPart {
        let project = &self.story.project;
        let scene = project.scene(&node.id.scene);
        let scene = scene.map_or(node.id.scene.as_str(), |scene| scene.title());
        let own = node.title.as_deref();
        let stage = visit.map(|visit| &visit.beat.stage);
        let shown = stage.and_then(|stage| {
            let cg = stage.cg.as_ref().map(|image| (AssetKind::Cg, image));
            cg.or(stage
                .background
                .as_ref()
                .map(|image| (AssetKind::Bg, image)))
        });
        let shown = shown.map(|(kind, image)| (kind, &image.key, &image.description));
        let picture = shown.map(|(kind, key, description)| MapPicture {
            path: project.asset(kind, key).map(str::to_owned),
            description: description.clone(),
        });
        MapPart {
            id: Some(node.id.to_string()),
            title: Some(self.title(own.unwrap_or(scene))),
            scene: own.map(|_| self.title(scene)),
            said: visit
                .map(|visit| visit.summary.clone())
                .filter(|said| !said.is_empty()),
            picture: picture.or_else(|| self.scenery(node)),
            endings: node
                .endings
                .iter()
                .map(|ending| {
                    let reached = self.persistent.endings.contains(&ending.id);
                    let title = ending.title.as_ref().unwrap_or(&ending.id);
                    MapEnding {
                        title: reached.then(|| self.title(title)),
                        reached,
                    }
                })
                .collect(),
            revisit: visit.is_some(),
            ..MapPart::default()
        }
    }
}
