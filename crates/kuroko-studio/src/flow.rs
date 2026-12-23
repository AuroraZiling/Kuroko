//! The story map: where each part of the story is drawn, and what connects
//! them.
//!
//! Parts stand in columns from the start of the story to its endings, in an
//! order in which few connections cross. What the author moves by hand is
//! kept in `.cache/flow-layout.json`, not in the script.

use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::Path,
};

use kuroko_project::{
    AssetKind, BeatKind, CheckReport, EdgeKind, Node, PERSISTENT_PREFIX, Project, Scenery,
};
use serde::{Deserialize, Serialize};

/// The file in the cache with what was moved by hand.
pub const FILE: &str = "flow-layout.json";

/// The version of that file.
const VERSION: u32 = 2;
/// How far apart the columns and the rows were when it had version 1.
const BEFORE: (f64, f64) = (384.0, 88.0);

/// How big a card is, in points: a picture as wide as the stage, and four
/// lines of text.
pub const CARD: (f64, f64) = (232.0, 236.0);

/// What is free between two columns: the words of a choice stand there.
const BESIDE: f64 = 176.0;
/// What is free between two cards of a column.
const BELOW: f64 = 28.0;
/// The room of a connection that passes a column.
const PASSING: f64 = 20.0;
/// What is free above the parts nothing leads to.
const APART: f64 = 104.0;
/// How many lines cross there side by side, and how far apart they are.
const LANES: usize = 5;
const LANE: f64 = 14.0;
/// As much of the first words as a card can have.
const WORDS: usize = 160;

/// Moved parts, by `scene#label`: the left and top edge of the card.
pub type Moved = BTreeMap<String, (f64, f64)>;

/// The story map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flow {
    /// Every part, by scene and then in the order of the script.
    pub parts: Vec<Part>,
    /// What connects them, in the same order.
    pub ways: Vec<Way>,
    /// What was moved, also what is not in the script at the moment.
    pub moved: Moved,
    /// How big a card is.
    pub card: (f64, f64),
}

/// A label, as a card.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    /// `scene#label`.
    pub id: String,
    /// The label's title, or its id.
    pub title: String,
    /// The title of its scene.
    pub scene: String,
    /// The scene's file.
    pub file: String,
    /// The line of its heading, from 0.
    pub line: u32,
    /// How many beats it has.
    pub beats: usize,
    /// What is behind everyone as it begins.
    pub picture: Option<Picture>,
    /// The first thing that is said.
    pub said: Option<Said>,
    /// The titles of its endings, or their ids.
    pub endings: Vec<String>,
    /// The story starts here.
    pub entry: bool,
    /// Something leads here from the start.
    pub reachable: bool,
    /// Some way through it just stops.
    pub dead_end: bool,
    /// Its left edge.
    pub x: f64,
    /// Its top edge.
    pub y: f64,
}

/// What is behind everyone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Picture {
    /// `bg` or `cg`.
    pub kind: AssetKind,
    /// The key scripts use.
    pub key: String,
    /// The file; nothing while it is still to be made.
    pub file: Option<String>,
    /// What it should show.
    pub description: Option<String>,
}

/// A line of the story.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Said {
    /// The name of who says it; nothing where nobody speaks.
    pub name: Option<String>,
    /// What the reader reads, with variables as they start.
    pub words: String,
}

/// A way from one part to another.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Way {
    /// Where it starts: an index of `parts`.
    pub from: usize,
    /// Where it leads; nothing when the script has no such label.
    pub to: Option<usize>,
    /// What the script calls the place it leads to.
    pub target: String,
    /// Why the story goes there.
    pub kind: EdgeKind,
    /// The words of the option.
    pub option: Option<String>,
    /// What has to be true, outermost first.
    pub conditions: Vec<String>,
    /// The line that says so, from 0.
    pub line: u32,
    /// Where it passes the columns between the two, as they were laid out.
    pub over: Vec<(f64, f64)>,
}

impl Flow {
    /// The story map of `project`, of which `report` was made.
    pub fn new(project: &Project, report: &CheckReport, moved: Moved) -> Self {
        let graph = &report.graph;
        let index: HashMap<_, _> = graph.nodes.iter().map(|node| &node.id).zip(0..).collect();
        let ways: Vec<Way> = graph
            .edges
            .iter()
            .map(|edge| Way {
                from: index[&edge.from],
                to: index.get(&edge.to).copied(),
                target: edge.to.to_string(),
                kind: edge.kind,
                option: edge.option.clone(),
                conditions: edge.conditions.clone(),
                line: edge.line.saturating_sub(1),
                over: Vec::new(),
            })
            .collect();
        let entry = index.get(&graph.entry).copied();
        let reachable: Vec<bool> = graph.nodes.iter().map(|node| node.reachable).collect();
        let links = ways.iter().filter_map(|way| Some((way.from, way.to?)));
        let laid = Laid::new(&reachable, entry, links.collect());
        let mut flow = Self {
            parts: Vec::with_capacity(graph.nodes.len()),
            ways,
            moved,
            card: CARD,
        };
        for (i, node) in graph.nodes.iter().enumerate() {
            let id = node.id.to_string();
            let (x, y) = *flow.moved.get(&id).unwrap_or(&laid.at[i]);
            let endings = node.endings.iter();
            let scene = project.scene_in(&node.file);
            let scene = scene.map(|scene| scene.title().to_owned());
            let picture = node.scenery.as_ref();
            flow.parts.push(Part {
                title: node.title.clone().unwrap_or_else(|| node.id.label.clone()),
                scene: scene.unwrap_or_else(|| node.id.scene.clone()),
                picture: picture.map(|scenery| picture_of(project, report, scenery)),
                said: said(project, node),
                file: node.file.clone(),
                line: node.line.saturating_sub(1),
                beats: node.beats,
                endings: endings
                    .map(|ending| ending.title.clone().unwrap_or_else(|| ending.id.clone()))
                    .collect(),
                entry: entry == Some(i),
                reachable: node.reachable,
                dead_end: node.dead_end,
                x,
                y,
                id,
            });
        }
        for way in &mut flow.ways {
            let Some(to) = way.to else { continue };
            let still = |i: usize| !flow.moved.contains_key(&flow.parts[i].id);
            // Beside a card that was moved the old way would be a detour.
            if still(way.from) && still(to) {
                way.over = laid.over.get(&(way.from, to)).cloned().unwrap_or_default();
            }
        }
        flow
    }
}

fn picture_of(project: &Project, report: &CheckReport, scenery: &Scenery) -> Picture {
    let Scenery {
        kind,
        key,
        description,
    } = scenery;
    // Elsewhere the script may say what it is to show.
    let elsewhere = || {
        let mut missing = report.unresolved.iter();
        let asset = missing.find(|asset| asset.kind == *kind && asset.key == *key)?;
        asset.description.clone()
    };
    // With variables in its name it is the picture the story starts with, or
    // else any that they can choose.
    let file = project.asset(*kind, &filled_in(project, key));
    let file = file.map(str::to_owned).or_else(|| {
        let choices = project.asset_choices(*kind, key);
        project.asset(*kind, choices.first()?).map(str::to_owned)
    });
    Picture {
        kind: *kind,
        key: key.clone(),
        file,
        description: description.clone().or_else(elsewhere),
    }
}

/// The first thing that is said in a part, whichever way the story takes.
fn said(project: &Project, node: &Node) -> Option<Said> {
    let scene = project.scene_in(&node.file)?;
    let mut beats = scene.label_beats(&node.id.label)?.beats.iter();
    let line = beats.find(|beat| matches!(beat.kind, BeatKind::Dialogue | BeatKind::Narration))?;
    let speaker = line.speaker.as_deref();
    let character = speaker.and_then(|speaker| project.cast.resolve(speaker));
    let name = character.map(|character| character.name.as_str());
    let words = filled_in(project, &line.text);
    Some(Said {
        name: name.or(speaker).map(str::to_owned),
        words: words.chars().take(WORDS).collect(),
    })
}

/// `text` with what its variables start as in place of `{{path}}`.
fn filled_in(project: &Project, text: &str) -> String {
    let manifest = &project.manifest;
    let mut words = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((path, after)) = after.split_once("}}") else {
            break;
        };
        let declared = match path.strip_prefix(PERSISTENT_PREFIX) {
            Some(name) => manifest.persistent_variables.get(name),
            None => manifest.variables.get(path),
        };
        let start = declared.map(|declared| declared.default.to_string());
        words.push_str(before);
        words.push_str(
            start
                .filter(|start| !start.is_empty())
                .as_deref()
                .unwrap_or(path),
        );
        rest = after;
    }
    words + rest
}

#[derive(Serialize, Deserialize)]
struct Kept {
    version: u32,
    parts: Moved,
}

/// What was moved in the game whose cache is `folder`.
pub fn moved(folder: &Path) -> Moved {
    let text = fs::read(folder.join(FILE)).unwrap_or_default();
    let kept = serde_json::from_slice::<Kept>(&text).ok();
    match kept {
        Some(Kept {
            version: VERSION,
            parts,
        }) => parts,
        // Cards were smaller, and stood closer.
        Some(Kept { version: 1, parts }) => {
            let (wide, high) = ((CARD.0 + BESIDE) / BEFORE.0, (CARD.1 + BELOW) / BEFORE.1);
            let spread =
                |(id, (x, y)): (String, (f64, f64))| (id, ((x * wide).round(), (y * high).round()));
            parts.into_iter().map(spread).collect()
        }
        // Losing it costs nothing but the arrangement.
        _ => Moved::new(),
    }
}

/// Keeps what was moved.
pub fn keep(folder: &Path, parts: Moved) -> io::Result<()> {
    let file = folder.join(FILE);
    if parts.is_empty() {
        return match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let kept = Kept {
        version: VERSION,
        parts,
    };
    kuroko_tools::files::replace(&file, &serde_json::to_vec_pretty(&kept)?)
}

/// Where everything is by itself.
struct Laid {
    at: Vec<(f64, f64)>,
    over: HashMap<(usize, usize), Vec<(f64, f64)>>,
}

impl Laid {
    fn new(reachable: &[bool], entry: Option<usize>, links: Vec<(usize, usize)>) -> Self {
        let mut laid = Self {
            at: vec![(0.0, 0.0); reachable.len()],
            over: HashMap::new(),
        };
        let mut top = 0.0;
        // What crosses from the parts of the story to the others, or back,
        // does so between the two, and not behind the cards.
        let mut between = 0.0;
        for told in [true, false] {
            let parts = (0..reachable.len()).filter(|part| reachable[*part] == told);
            let parts: Vec<usize> = entry
                .filter(|entry| reachable[*entry] == told)
                .into_iter()
                .chain(parts.filter(|part| Some(*part) != entry))
                .collect();
            if !parts.is_empty() {
                top = laid.lay(&parts, &links, top) + APART;
            }
            if told {
                between = top - APART / 2.0;
            }
        }
        let crossing = links
            .iter()
            .filter(|(from, to)| reachable[*from] != reachable[*to]);
        for (nth, &(from, to)) in crossing.enumerate() {
            let y = between + (nth % LANES) as f64 * LANE - (LANES - 1) as f64 * LANE / 2.0;
            let column = |part: usize| (laid.at[part].0 / (CARD.0 + BESIDE)).round() as usize;
            let passed = column(from) + 1..column(to);
            let middle = |column| column as f64 * (CARD.0 + BESIDE) + CARD.0 / 2.0;
            let over: Vec<_> = passed.map(|column| (middle(column), y)).collect();
            laid.over.insert((from, to), over);
        }
        laid
    }

    /// Lays out `parts`, the first of them first, below `top`. Returns where
    /// they end.
    fn lay(&mut self, parts: &[usize], links: &[(usize, usize)], top: f64) -> f64 {
        let place: HashMap<usize, usize> = parts.iter().copied().zip(0..).collect();
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); parts.len()];
        for (from, to) in links {
            if let (Some(&from), Some(&to)) = (place.get(from), place.get(to))
                && from != to
                && !next[from].contains(&to)
            {
                next[from].push(to);
            }
        }
        let order = straighten(&mut next);
        let mut columns = Columns::new(&order, &next);
        columns.untangle();
        let y = columns.stack();
        let least = y.iter().copied().fold(f64::INFINITY, f64::min);
        let mut end = top;
        for (cell, y) in columns.cells.iter().zip(&y) {
            let x = cell.column as f64 * (CARD.0 + BESIDE);
            let y = (y - least + top).round();
            match cell.kind {
                Kind::Card(part) => {
                    self.at[parts[part]] = (x, y);
                    end = f64::max(end, y + CARD.1);
                }
                Kind::Passing { from, to } => {
                    let way = self.over.entry((parts[from], parts[to])).or_default();
                    way.push((x + CARD.0 / 2.0, y + PASSING / 2.0));
                    end = f64::max(end, y + PASSING);
                }
            }
        }
        for way in self.over.values_mut() {
            way.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        end
    }
}

/// Takes out what leads back, so that everything leads on. Returns the parts
/// in an order in which each comes before those it leads to.
fn straighten(next: &mut [Vec<usize>]) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        Now,
        Done,
    }
    let mut seen = vec![Seen::No; next.len()];
    let mut order = Vec::with_capacity(next.len());
    for first in 0..next.len() {
        if seen[first] != Seen::No {
            continue;
        }
        seen[first] = Seen::Now;
        let mut path = vec![(first, 0)];
        while let Some((part, step)) = path.last_mut() {
            let part = *part;
            let Some(&to) = next[part].get(*step) else {
                seen[part] = Seen::Done;
                order.push(part);
                path.pop();
                continue;
            };
            match seen[to] {
                Seen::Now => {
                    next[part].remove(*step);
                }
                Seen::Done => *step += 1,
                Seen::No => {
                    *step += 1;
                    seen[to] = Seen::Now;
                    path.push((to, 0));
                }
            }
        }
    }
    order.reverse();
    order
}

#[derive(Clone, Copy)]
enum Kind {
    Card(usize),
    /// A way passes here.
    Passing {
        from: usize,
        to: usize,
    },
}

struct Cell {
    kind: Kind,
    column: usize,
    /// What leads here, in the column before.
    before: Vec<usize>,
    /// Where it leads, in the column after.
    after: Vec<usize>,
}

impl Cell {
    fn height(&self) -> f64 {
        match self.kind {
            Kind::Card(_) => CARD.1,
            Kind::Passing { .. } => PASSING,
        }
    }
}

struct Columns {
    cells: Vec<Cell>,
    /// The cells of each column, from the top.
    columns: Vec<Vec<usize>>,
}

impl Columns {
    fn new(order: &[usize], next: &[Vec<usize>]) -> Self {
        let mut column = vec![0; next.len()];
        for &part in order {
            for &to in &next[part] {
                column[to] = column[to].max(column[part] + 1);
            }
        }
        let mut cells: Vec<Cell> = (0..next.len())
            .map(|part| Cell {
                kind: Kind::Card(part),
                column: column[part],
                before: Vec::new(),
                after: Vec::new(),
            })
            .collect();
        let count = column.iter().max().map_or(0, |last| last + 1);
        let mut columns = vec![Vec::new(); count];
        for &part in order {
            columns[column[part]].push(part);
        }
        for &from in order {
            for &to in &next[from] {
                let mut last = from;
                let between = columns.iter_mut().enumerate();
                for (at, cards) in between.take(column[to]).skip(column[from] + 1) {
                    cells.push(Cell {
                        kind: Kind::Passing { from, to },
                        column: at,
                        before: vec![last],
                        after: Vec::new(),
                    });
                    let cell = cells.len() - 1;
                    cells[last].after.push(cell);
                    cards.push(cell);
                    last = cell;
                }
                cells[last].after.push(to);
                cells[to].before.push(last);
            }
        }
        Self { cells, columns }
    }

    /// Sorts each column by what its cells are connected to, back and forth,
    /// and keeps the order with the fewest crossings.
    fn untangle(&mut self) {
        const ROUNDS: usize = 12;
        let mut best = self.columns.clone();
        let mut fewest = self.crossings();
        for round in 0..ROUNDS {
            if fewest == 0 {
                break;
            }
            let forth = round % 2 == 0;
            let count = self.columns.len();
            for step in 1..count {
                let column = if forth { step } else { count - 1 - step };
                let beside = if forth { column - 1 } else { column + 1 };
                let rank = ranks(&self.columns[beside], self.cells.len());
                let cells = &self.cells;
                let mean = |cell: usize, own: usize| {
                    let cell = &cells[cell];
                    let links = if forth { &cell.before } else { &cell.after };
                    match links.len() {
                        0 => own as f64,
                        many => links.iter().map(|l| rank[*l]).sum::<usize>() as f64 / many as f64,
                    }
                };
                let mut sorted: Vec<(f64, usize)> = self.columns[column]
                    .iter()
                    .enumerate()
                    .map(|(own, cell)| (mean(*cell, own), *cell))
                    .collect();
                sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.columns[column] = sorted.into_iter().map(|(_, cell)| cell).collect();
            }
            let crossings = self.crossings();
            if crossings < fewest {
                fewest = crossings;
                best.clone_from(&self.columns);
            }
        }
        self.columns = best;
    }

    /// How many pairs of connections cross.
    fn crossings(&self) -> usize {
        let mut crossings = 0;
        for pair in self.columns.windows(2) {
            let rank = ranks(&pair[1], self.cells.len());
            // Counted from the top: what came before and ends further down.
            let mut ends: Vec<usize> = Vec::new();
            for cell in &pair[0] {
                let mut own: Vec<usize> =
                    self.cells[*cell].after.iter().map(|l| rank[*l]).collect();
                own.sort_unstable();
                for end in &own {
                    crossings += ends.len() - ends.partition_point(|other| other <= end);
                }
                for end in own {
                    let at = ends.partition_point(|other| *other <= end);
                    ends.insert(at, end);
                }
            }
        }
        crossings
    }

    /// The top edge of every cell: as near to what it is connected to as the
    /// others of its column let it.
    fn stack(&self) -> Vec<f64> {
        const ROUNDS: usize = 16;
        let mut middle = vec![0.0; self.cells.len()];
        for column in &self.columns {
            let mut y = 0.0;
            for cell in column {
                let height = self.cells[*cell].height();
                middle[*cell] = y + height / 2.0;
                y += height + BELOW;
            }
        }
        for round in 0..ROUNDS {
            let forth = round % 2 == 0;
            let count = self.columns.len();
            for step in 0..count {
                let column = &self.columns[if forth { step } else { count - 1 - step }];
                let wanted: Vec<f64> = column
                    .iter()
                    .map(|cell| {
                        let Cell { before, after, .. } = &self.cells[*cell];
                        // To and fro everything lines up along the whole
                        // story; at last each stands between its two sides.
                        let (before, after): (&[usize], &[usize]) = match round {
                            _ if round + 2 >= ROUNDS => (before, after),
                            _ if forth => (before, &[]),
                            _ => (&[], after),
                        };
                        let links = || before.iter().chain(after);
                        match links().count() {
                            0 => middle[*cell],
                            many => links().map(|l| middle[*l]).sum::<f64>() / many as f64,
                        }
                    })
                    .collect();
                for (cell, y) in column.iter().zip(self.fit(column, &wanted)) {
                    middle[*cell] = y;
                }
            }
        }
        let cells = self.cells.iter().zip(middle);
        cells.map(|(cell, y)| y - cell.height() / 2.0).collect()
    }

    /// The places nearest to `wanted` at which the cells of a column do not
    /// touch: cells that would are moved together, each by its share.
    fn fit(&self, column: &[usize], wanted: &[f64]) -> Vec<f64> {
        /// Cells that stand close, by the place of the first.
        struct Group {
            sum: f64,
            count: usize,
        }
        let mut offsets = Vec::with_capacity(column.len());
        let mut offset = 0.0;
        for (i, cell) in column.iter().enumerate() {
            if let Some(above) = i.checked_sub(1).map(|above| column[above]) {
                let heights = self.cells[above].height() + self.cells[*cell].height();
                offset += heights / 2.0 + BELOW;
            }
            offsets.push(offset);
        }
        let mut groups: Vec<Group> = Vec::new();
        for (wanted, offset) in wanted.iter().zip(&offsets) {
            let mut group = Group {
                sum: wanted - offset,
                count: 1,
            };
            while let Some(above) = groups.last() {
                if above.sum / above.count as f64 <= group.sum / group.count as f64 {
                    break;
                }
                group.sum += above.sum;
                group.count += above.count;
                groups.pop();
            }
            groups.push(group);
        }
        let starts = groups
            .iter()
            .flat_map(|group| std::iter::repeat_n(group.sum / group.count as f64, group.count));
        starts
            .zip(&offsets)
            .map(|(start, offset)| start + offset)
            .collect()
    }
}

/// The place of each cell in a column, by cell.
fn ranks(column: &[usize], cells: usize) -> Vec<usize> {
    let mut ranks = vec![0; cells];
    for (rank, cell) in column.iter().enumerate() {
        ranks[*cell] = rank;
    }
    ranks
}

#[cfg(test)]
mod tests {
    use kuroko_project::MemorySource;

    use super::*;

    fn flow(script: &str, moved: Moved) -> Flow {
        let source = MemorySource::new()
            .with("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a", "entry_label": "start",
                "variables": { "player.name": { "type": "string", "default": "Yuma" }, "note": { "type": "string", "default": "" } } }"#)
            .with("characters/rin.yaml", "id: rin\nname: Rin\naliases: [the clerk]\n")
            .with("assets/bg/hill.png", "a picture")
            .with("scenes/a.scene.md", script);
        let loaded = Project::load(&source).expect("a game");
        let report = kuroko_project::check(&loaded);
        Flow::new(&loaded.project, &report, moved)
    }

    fn part<'a>(flow: &'a Flow, label: &str) -> &'a Part {
        let id = format!("a#{label}");
        flow.parts
            .iter()
            .find(|part| part.id == id)
            .expect("a part")
    }

    /// No two cards touch.
    fn apart(flow: &Flow) {
        for (i, a) in flow.parts.iter().enumerate() {
            for b in &flow.parts[i + 1..] {
                let beside = (a.x - b.x).abs() >= CARD.0 + BESIDE;
                let below = (a.y - b.y).abs() >= CARD.1 + BELOW - 1.0;
                assert!(beside || below, "{} and {} touch", a.id, b.id);
            }
        }
    }

    const BRANCHES: &str = "## start\n\nOne.\n\n@choice\n- Left -> @jump #left\n- Right [if: true] -> @jump #right\n\n\
        ## left\n\nTwo.\n\n@jump #end\n\n## right\n\nThree.\n\n@jump #middle\n\n## middle\n\nFour.\n\n@jump #end\n\n\
        ## end | The end\n\nFive.\n\n@jump #start\n\n## lost\n\nSix.\n\n@jump #nowhere\n";

    #[test]
    fn parts_stand_in_the_order_of_the_story() {
        let flow = flow(BRANCHES, Moved::new());
        apart(&flow);
        let x = |label| part(&flow, label).x;
        assert_eq!(x("start"), 0.0);
        assert!(x("start") < x("left") && x("left") == x("right"));
        assert!(x("right") < x("middle") && x("middle") < x("end"));
        assert!(part(&flow, "start").entry && !part(&flow, "left").entry);
        assert_eq!(part(&flow, "end").title, "The end");
        // Nothing leads there: it stands below the story.
        let lost = part(&flow, "lost");
        assert!(!lost.reachable);
        assert!(
            flow.parts
                .iter()
                .all(|part| part.id == lost.id || part.y < lost.y)
        );

        let ways: Vec<_> = flow
            .ways
            .iter()
            .map(|way| (way.from, way.to, way.over.len()))
            .collect();
        // `left` leads past the column of `middle`; the way back is drawn by
        // itself, and `nowhere` is not there.
        assert_eq!(
            ways,
            [
                (0, Some(1), 0),
                (0, Some(2), 0),
                (1, Some(4), 1),
                (2, Some(3), 0),
                (3, Some(4), 0),
                (4, Some(0), 0),
                (5, None, 0)
            ]
        );
        assert_eq!(flow.ways[1].option.as_deref(), Some("Right"));
        assert_eq!(flow.ways[1].conditions, ["true"]);
        assert_eq!(flow.ways[6].target, "a#nowhere");
        assert_eq!(flow.ways[0].line, 5);
    }

    #[test]
    fn what_was_moved_stays() {
        let moved = Moved::from([
            ("a#left".to_owned(), (-40.0, 500.0)),
            ("gone#x".to_owned(), (1.0, 2.0)),
        ]);
        let flow = flow(BRANCHES, moved.clone());
        assert_eq!(
            (part(&flow, "left").x, part(&flow, "left").y),
            (-40.0, 500.0)
        );
        assert_eq!(flow.moved, moved);
        assert!(flow.ways[2].over.is_empty());

        let folder = crate::workspace::tests::Folder::new("flow");
        assert_eq!(super::moved(&folder.0), Moved::new());
        keep(&folder.0, moved.clone()).expect("written");
        assert_eq!(super::moved(&folder.0), moved);
        keep(&folder.0, Moved::new()).expect("removed");
        keep(&folder.0, Moved::new()).expect("nothing to remove");
        assert!(!folder.0.join(FILE).exists());
        fs::write(folder.0.join(FILE), "{ broken").expect("written");
        assert_eq!(super::moved(&folder.0), Moved::new());
    }

    #[test]
    fn what_was_moved_among_smaller_cards_is_spread_out() {
        let folder = crate::workspace::tests::Folder::new("flow-before");
        let before = r#"{ "version": 1, "parts": { "a#one": [384, 88], "a#two": [-192, 44] } }"#;
        fs::write(folder.0.join(FILE), before).expect("written");
        let one_on = (CARD.0 + BESIDE, CARD.1 + BELOW);
        let moved = super::moved(&folder.0);
        assert_eq!(moved["a#one"], one_on);
        assert_eq!(moved["a#two"], (one_on.0 / -2.0, one_on.1 / 2.0));
    }

    #[test]
    fn a_card_has_a_picture_and_the_first_words() {
        let flow = flow(
            "## start\n\n@bg hill\n\n@choice\n- On -> @jump #talk\n\n## talk\n\n**the clerk**: {{player.name}}, {{note}} {w=0.3}{wave}come{/wave}.\n\n\
             @bg sea\n\n@jump #sea\n\n## sea\n\n**Nobody**: Hm.\n\n@cg pier \"A pier\"\n\n@jump #pier\n\n## pier\n\nWood.\n",
            Moved::new(),
        );
        // It is asked something, and nothing is said.
        assert_eq!(part(&flow, "start").said, None);
        let talk = part(&flow, "talk");
        let hill = Picture {
            kind: AssetKind::Bg,
            key: "hill".to_owned(),
            file: Some("assets/bg/hill.png".to_owned()),
            description: None,
        };
        assert_eq!(talk.picture, Some(hill));
        let rin = Said {
            name: Some("Rin".to_owned()),
            words: "Yuma, note come.".to_owned(),
        };
        assert_eq!(talk.said, Some(rin));
        let sea = part(&flow, "sea");
        assert_eq!(sea.picture.as_ref().and_then(|sea| sea.file.clone()), None);
        // Somebody without a card of their own.
        let nobody = sea.said.as_ref().and_then(|said| said.name.as_deref());
        assert_eq!(nobody, Some("Nobody"));
        let pier = part(&flow, "pier");
        let description = pier
            .picture
            .as_ref()
            .and_then(|pier| pier.description.as_deref());
        assert_eq!(description, Some("A pier"));
        assert_eq!(
            pier.said.as_ref().and_then(|said| said.name.as_deref()),
            None
        );
    }

    #[test]
    fn what_joins_the_story_passes_between() {
        // Nothing leads to `lost`, which leads past two columns to the end.
        let flow = flow(
            "## start\n\nOne.\n\n## two\n\nTwo.\n\n## three\n\nThree.\n\n## end\n\nFour.\n\n@ending x\n\n\
             ## lost\n\nFive.\n\n@jump #end\n",
            Moved::new(),
        );
        let way = flow.ways.last().expect("a way");
        assert_eq!(way.over.len(), 2);
        let told = part(&flow, "end").y + CARD.1;
        let lost = part(&flow, "lost").y;
        assert!(way.over.iter().all(|(_, y)| told < *y && *y < lost));
    }

    #[test]
    fn a_long_story_has_few_crossings() {
        use std::fmt::Write as _;
        // Thirty chapters of four parts each that all come together again.
        let mut script = "## start\n\nBegin.\n\n@jump #c0\n\n".to_owned();
        for i in 0..30 {
            write!(
                script,
                "## c{i}\n\nLine.\n\n@choice\n- A -> @jump #a{i}\n- B -> @jump #b{i}\n- D -> @jump #d{i}\n\n\
                 ## a{i}\n\nLine.\n\n@jump #c{n}\n\n## b{i}\n\nLine.\n\n@jump #c{n}\n\n## d{i}\n\nLine.\n\n@jump #c{n}\n\n",
                n = i + 1
            )
            .expect("text");
        }
        script.push_str("## c30\n\nEnd.\n\n@ending done\n");
        let flow = flow(&script, Moved::new());
        assert_eq!(flow.parts.len(), 122);
        apart(&flow);
        // Everything that comes together does so in the middle.
        let start = part(&flow, "start").y;
        assert!((0..=30).all(|i| (part(&flow, &format!("c{i}")).y - start).abs() < 2.0));
    }

    #[test]
    fn crossings_are_counted() {
        // 0 and 1 lead to 2 and 3, once straight and once across.
        let straight = Columns::new(&[0, 1, 2, 3], &[vec![2], vec![3], vec![], vec![]]);
        assert_eq!(straight.crossings(), 0);
        let mut across = Columns::new(&[0, 1, 2, 3], &[vec![3], vec![2], vec![], vec![]]);
        assert_eq!(across.crossings(), 1);
        across.untangle();
        assert_eq!(across.crossings(), 0);
        let all = Columns::new(&[0, 1, 2, 3], &[vec![2, 3], vec![2, 3], vec![], vec![]]);
        assert_eq!(all.crossings(), 1);
    }
}
