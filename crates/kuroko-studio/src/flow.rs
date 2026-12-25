//! The story map: where each part of the story is drawn, and what connects
//! them.
//!
//! Parts stand in columns from the start of the story to its endings, in an
//! order in which few connections cross. What the author moves by hand is
//! kept in `.cache/flow-layout.json`, not in the script.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::Path,
};

use kuroko_project::{
    AssetKind, BeatKind, CheckReport, EdgeKind, Layout, Node, PERSISTENT_PREFIX, Project, Scenery,
    Spacing,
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
const SPACING: Spacing = Spacing {
    card: CARD,
    beside: BESIDE,
    below: BELOW,
    passing: 20.0,
    apart: 104.0,
    lane: 14.0,
};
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
    /// How many parts it stands for: all of a scene that is folded into one
    /// card, whose id is that of the scene. Nothing for a label.
    pub folds: usize,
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
    /// What the option sets: `trust += 1`.
    pub effects: Vec<String>,
    /// The line that says so, from 0.
    pub line: u32,
    /// Where it passes the columns between the two, as they were laid out.
    pub over: Vec<(f64, f64)>,
}

impl Flow {
    /// The story map of `project`, of which `report` was made. Each scene
    /// whose file is in `folded` is one card.
    pub fn new(
        project: &Project,
        report: &CheckReport,
        moved: Moved,
        folded: &BTreeSet<String>,
    ) -> Self {
        let graph = &report.graph;
        // The labels of each card, and the card of each label.
        let mut cards: Vec<Vec<&Node>> = Vec::with_capacity(graph.nodes.len());
        let mut index = HashMap::with_capacity(graph.nodes.len());
        for node in &graph.nodes {
            let folds = folded.contains(&node.file);
            match cards.last_mut() {
                Some(card) if folds && card[0].file == node.file => card.push(node),
                _ => cards.push(vec![node]),
            }
            index.insert(&node.id, cards.len() - 1);
        }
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
                effects: edge.effects.clone(),
                line: edge.line.saturating_sub(1),
                over: Vec::new(),
            })
            // What goes on inside of a folded scene is not on the map.
            .filter(|way| way.to != Some(way.from) || !folded.contains(&cards[way.from][0].file))
            .collect();
        let entry = index.get(&graph.entry).copied();
        let any = |card: &[&Node], is: fn(&Node) -> bool| card.iter().any(|node| is(node));
        let reachable: Vec<bool> = cards
            .iter()
            .map(|card| any(card, |node| node.reachable))
            .collect();
        let links = ways.iter().filter_map(|way| Some((way.from, way.to?)));
        let laid = Layout::new(SPACING, &reachable, entry, &links.collect::<Vec<_>>());
        let mut flow = Self {
            parts: Vec::with_capacity(cards.len()),
            ways,
            moved,
            card: CARD,
        };
        for (i, card) in cards.iter().enumerate() {
            let node = card[0];
            let folds = folded.contains(&node.file);
            let id = match folds {
                true => node.id.scene.clone(),
                false => node.id.to_string(),
            };
            let (x, y) = *flow.moved.get(&id).unwrap_or(&laid.at[i]);
            let endings = card.iter().flat_map(|node| &node.endings);
            let scene = project.scene_in(&node.file);
            let scene = scene.map(|scene| scene.title().to_owned());
            let scene = scene.unwrap_or_else(|| node.id.scene.clone());
            let title = match folds {
                true => scene.clone(),
                false => node.title.clone().unwrap_or_else(|| node.id.label.clone()),
            };
            let picture = node.scenery.as_ref();
            flow.parts.push(Part {
                title,
                scene,
                picture: picture.map(|scenery| picture_of(project, report, scenery)),
                said: said(project, node),
                file: node.file.clone(),
                line: node.line.saturating_sub(1),
                beats: card.iter().map(|node| node.beats).sum(),
                folds: if folds { card.len() } else { 0 },
                endings: endings
                    .map(|ending| ending.title.clone().unwrap_or_else(|| ending.id.clone()))
                    .collect(),
                entry: entry == Some(i),
                reachable: reachable[i],
                dead_end: any(card, |node| node.dead_end),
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

#[cfg(test)]
mod tests {
    use kuroko_project::MemorySource;

    use super::*;

    fn flow(script: &str, moved: Moved) -> Flow {
        folded(script, moved, &[])
    }

    fn folded(script: &str, moved: Moved, scenes: &[&str]) -> Flow {
        let source = MemorySource::new()
            .with("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a", "entry_label": "start",
                "variables": { "player.name": { "type": "string", "default": "Yuma" }, "note": { "type": "string", "default": "" } } }"#)
            .with("characters/rin.yaml", "id: rin\nname: Rin\naliases: [the clerk]\n")
            .with("assets/bg/hill.png", "a picture")
            .with("scenes/a.scene.md", script);
        let beyond = "---\ntitle: Beyond\n---\n\n## start\n\nSeven.\n\n@ending far \"Far\"\n\n## more\n\nEight.\n";
        let source = match script.contains("b#start") {
            true => source.with("scenes/b.scene.md", beyond),
            false => source,
        };
        let loaded = Project::load(&source).expect("a game");
        let report = kuroko_project::check(&loaded);
        let scenes = scenes.iter().map(|scene| (*scene).to_owned()).collect();
        Flow::new(&loaded.project, &report, moved, &scenes)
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
    fn a_folded_scene_is_one_card() {
        let script = "## start\n\nOne.\n\n@choice\n- Stay -> @set met = true; @set trust += 1; @jump #on\n- Go -> @jump b#start\n\n\
             ## on\n\nTwo.\n\n@jump b#start\n\n## lost\n\n@jump #nowhere\n";
        let open = folded(script, Moved::new(), &[]);
        assert_eq!(open.parts.len(), 5);
        assert!(open.parts.iter().all(|part| part.folds == 0));
        assert_eq!(open.ways[0].effects, ["met = true", "trust += 1"]);
        assert!(open.ways[1..].iter().all(|way| way.effects.is_empty()));

        let moved = Moved::from([
            ("a".to_owned(), (7.0, 8.0)),
            ("a#on".to_owned(), (1.0, 2.0)),
        ]);
        let flow = folded(script, moved, &["scenes/a.scene.md"]);
        let [scene, start, more] = flow.parts.as_slice() else {
            panic!("one card, and two parts");
        };
        assert_eq!((scene.id.as_str(), scene.folds, scene.beats), ("a", 3, 3));
        assert_eq!((scene.x, scene.y), (7.0, 8.0));
        assert!(scene.entry && scene.reachable);
        assert_eq!((start.id.as_str(), more.folds), ("b#start", 0));
        // The ways inside are gone; those that lead out, or nowhere, are its own.
        let ways: Vec<_> = flow.ways.iter().map(|way| (way.from, way.to)).collect();
        assert_eq!(ways, [(0, Some(1)), (0, Some(1)), (0, None)]);

        let both = folded(
            script,
            Moved::new(),
            &["scenes/a.scene.md", "scenes/b.scene.md"],
        );
        apart(&both);
        assert_eq!(both.parts[1].title, "Beyond");
        assert_eq!(both.parts[1].endings, ["Far"]);
        assert!(both.parts[0].x < both.parts[1].x);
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
}
