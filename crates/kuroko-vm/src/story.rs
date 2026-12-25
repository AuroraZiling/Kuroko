//! A project ready to be played.

use std::sync::OnceLock;

use kuroko_project::{AssetKind, BeatAnchor, CallSpec, Project, Scene, StoryGraph, TITLE_KEY};
use kuroko_script::{Expr, Value, ast::CallDirective, parse_expr};
use serde::Serialize;

use crate::{
    compile::{Op, Program, StopOp},
    error::Location,
    influence::Influence,
    language::Languages,
    replay::{Unlock, Within},
};

/// How many results of one `@random` are tried.
pub(crate) const ROLLS_TRIED: i128 = 100;

/// A project compiled for the VM. It is immutable, so that any number of VMs
/// can share it.
#[derive(Debug)]
pub struct Story {
    pub(crate) project: Project,
    pub(crate) program: Program,
    /// How its labels connect.
    pub(crate) graph: StoryGraph,
    endings: Vec<EndingInfo>,
    /// The labels and expressions of the built-in HUD.
    pub(crate) hud: Vec<(String, Expr)>,
    pub(crate) languages: Languages,
    influence: OnceLock<Influence>,
    /// When each replay opens.
    pub(crate) unlocks: OnceLock<Vec<Unlock>>,
}

/// An ending the story declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndingInfo {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: Option<String>,
}

/// A CG the story shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GalleryImage {
    /// The key scripts use.
    pub key: String,
    /// What it should show, for the placeholder.
    pub description: Option<String>,
    /// The file.
    pub path: Option<String>,
}

/// A piece of music the story plays.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MusicPiece {
    /// The key scripts use.
    pub key: String,
    /// The file.
    pub path: Option<String>,
    /// Where the loop starts, in seconds, as the script first has it.
    pub loop_start: Option<f64>,
    /// Where the loop ends, in seconds.
    pub loop_end: Option<f64>,
}

impl Story {
    /// Compiles `project`. References that lead nowhere are passed over while
    /// playing; run [`check`](kuroko_project::check()) to find them.
    pub fn new(project: Project) -> Self {
        Self::compiled(project, None)
    }

    /// The story, or the part of it that is `within` some labels.
    pub(crate) fn compiled(project: Project, within: Option<&Within>) -> Self {
        let program = Program::new(&project, within);
        let mut graph = StoryGraph::new(&project);
        if let Some(within) = within {
            graph.nodes.retain(|node| within.has(&node.id));
        }
        let endings = graph
            .endings()
            .into_iter()
            .map(|(id, title)| EndingInfo {
                id: id.to_owned(),
                title: title.map(str::to_owned),
            })
            .collect();
        let hud = &project.theme.hud;
        let items = hud.items.iter().filter(|_| hud.enabled);
        let hud = items
            .filter_map(|item| Some((item.label.clone(), parse_expr(&item.expr, 0).ok()?)))
            .collect();
        Self {
            languages: Languages::new(&project, &program),
            project,
            program,
            graph,
            endings,
            hud,
            influence: OnceLock::new(),
            unlocks: OnceLock::new(),
        }
    }

    /// The project.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Every ending, by id.
    pub fn endings(&self) -> &[EndingInfo] {
        &self.endings
    }

    /// Every CG that unlocks in the gallery, in script order.
    pub fn gallery(&self) -> &[GalleryImage] {
        &self.program.gallery
    }

    /// Every piece of music, in script order.
    pub fn music(&self) -> &[MusicPiece] {
        &self.program.music
    }

    /// The music of the title screen and of the story in the order of the music
    /// room, with what the room leaves out.
    pub fn pieces(&self) -> Vec<MusicPiece> {
        let title = self.project.asset(AssetKind::Bgm, TITLE_KEY);
        let title = title.map(|path| MusicPiece {
            key: TITLE_KEY.to_owned(),
            path: Some(path.to_owned()),
            loop_start: None,
            loop_end: None,
        });
        let story = self.music().iter().cloned();
        let mut pieces: Vec<_> = title
            .into_iter()
            .chain(story.filter(|piece| piece.key != TITLE_KEY))
            .collect();
        let told = &self.project.manifest.music;
        let place = |piece: &MusicPiece| told.get(&piece.key).and_then(|told| told.order);
        // Those without a place come last, as they are.
        pieces.sort_by_key(|piece| (place(piece).is_none(), place(piece)));
        pieces
    }

    /// Whether a menu of the story gives the player only so much time.
    pub fn timed(&self) -> bool {
        let timed = |op: &Op| matches!(op, Op::Beat { stop: StopOp::Choice { limit, .. }, .. } if limit.is_some());
        self.program.ops.iter().any(timed)
    }

    /// How many beats the story has.
    pub fn beat_count(&self) -> usize {
        self.program.beats.len()
    }

    /// Which variables matter where. Only trying things out needs it.
    pub(crate) fn influence(&self) -> &Influence {
        self.influence
            .get_or_init(|| Influence::new(&self.program, &self.project.manifest))
    }

    /// Where an op was written.
    pub(crate) fn location(&self, op: usize) -> Location {
        let origin = self.program.origins[op];
        let scene = self.scene_at(origin.scene);
        let (line, col) = scene.line_col(origin.offset);
        Location {
            file: scene.file.clone(),
            line,
            col,
        }
    }

    fn scene_at(&self, index: usize) -> &Scene {
        let id = &self.program.scenes[index];
        self.project
            .scene(id)
            .expect("compiled scenes are in the project")
    }

    /// The scene, label and position of the beat stopped at by `op`.
    pub(crate) fn beat_at(&self, op: usize) -> (&Scene, &str, usize) {
        let Op::Beat { beat, .. } = &self.program.ops[op] else {
            unreachable!("only beats have a position")
        };
        let beat = &self.program.beats[*beat];
        (self.scene_at(beat.scene), &beat.label, beat.ordinal)
    }

    pub(crate) fn anchor(&self, op: usize) -> BeatAnchor {
        let (scene, label, ordinal) = self.beat_at(op);
        scene
            .anchor(label, ordinal)
            .expect("beats are numbered as the project numbers them")
    }

    /// The keys a player's profile may remember a beat by: the one it is
    /// written under now, then the one from before the beat had a frozen id.
    pub(crate) fn profile_keys(&self, op: usize) -> impl Iterator<Item = String> + use<> {
        let anchor = self.anchor(op);
        let unfrozen = format!("{}#{}:{}", anchor.scene, anchor.label, anchor.text_hash);
        anchor.beat_id.into_iter().chain([unfrozen])
    }

    /// The key under which a player's profile remembers having read a beat.
    pub(crate) fn seen_key(&self, op: usize) -> String {
        let mut keys = self.profile_keys(op);
        keys.next().expect("every beat has a key")
    }

    /// The voice that the line at `op` finds by itself, in `language` first.
    pub(crate) fn auto_voice(&self, op: usize, language: Option<&str>) -> Option<String> {
        if !self.project.manifest.audio.auto_voice {
            return None;
        }
        let (scene, label, ordinal) = self.beat_at(op);
        let beat = &scene.label_beats(label)?.beats.get(ordinal)?;
        let id = beat.id.as_ref()?;
        self.project.auto_voice(&scene.id, id, language)
    }

    /// The results to try of the `@random` at `op`, whose range is from `low` to
    /// `high`: nothing, unless the story goes by it and there is more than one.
    /// The first is the lowest. Of a range with too many, some are left out.
    pub(crate) fn rolls_to_try(&self, op: usize, low: i64, high: i64) -> Vec<i64> {
        let Op::Random { var, .. } = &self.program.ops[op] else {
            return Vec::new();
        };
        if low == high || !self.influence().has(op + 1, var) {
            return Vec::new();
        }
        let steps = i128::from(high) - i128::from(low);
        let last = steps.min(ROLLS_TRIED - 1);
        let tried = (0..=last).map(|i| (i128::from(low) + steps * i / last) as i64);
        tried.collect()
    }

    /// Whether the beat at `op` is a menu.
    pub(crate) fn is_choice(&self, op: usize) -> bool {
        let op = &self.program.ops[op];
        matches!(
            op,
            Op::Beat {
                stop: StopOp::Choice { .. },
                ..
            }
        )
    }

    /// The first op of an option of the menu at `op`.
    pub(crate) fn option_target(&self, op: usize, option: usize) -> Option<usize> {
        match &self.program.ops[op] {
            Op::Beat {
                stop: StopOp::Choice { options, .. },
                ..
            } => options.get(option).map(|option| option.target),
            _ => None,
        }
    }

    /// What a call returns in playtests.
    pub(crate) fn mock_return(&self, target: &str) -> Option<Value> {
        self.project
            .extensions
            .calls
            .get(target)?
            .mock_return
            .clone()
    }

    /// The call at `op`, if the story goes by what it returns.
    pub(crate) fn deciding_call(&self, op: usize) -> Option<&CallDirective> {
        let Op::Beat {
            stop: StopOp::Call(call),
            ..
        } = &self.program.ops[op]
        else {
            return None;
        };
        let var = call.bind.as_ref()?;
        self.influence().has(op + 1, var).then_some(call)
    }

    /// What there is to try at the call at `op`: nothing, unless the story goes
    /// by what it returns and that can be more than its mock, which is the first.
    pub(crate) fn returns_to_try(&self, op: usize) -> Vec<Value> {
        let call = self.deciding_call(op);
        let spec = call.and_then(|call| self.project.extensions.calls.get(&call.target));
        let returns = spec.map(CallSpec::mock_returns).unwrap_or_default();
        if returns.len() > 1 {
            returns
        } else {
            Vec::new()
        }
    }
}
