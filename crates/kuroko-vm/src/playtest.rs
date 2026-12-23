//! Headless playtests.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::Arc,
};

use kuroko_project::BeatKind;
use kuroko_script::{Code, Diagnostic, Span};
use serde::Serialize;

use crate::{
    error::{Location, VmError},
    explore::{Explorer, Leg, Order, Walker, digest},
    persistent::PersistentStore,
    story::{EndingInfo, Story},
    text::plain,
    vars::StoryVars,
    view::Beat,
    vm::Vm,
};

/// Bounds of a playtest.
#[derive(Debug, Clone, Copy)]
pub struct PlaytestLimits {
    /// How many beats a sweep passes in all, or a route on its own.
    pub beats: usize,
    /// How often a sweep starts over with what earlier playthroughs unlocked.
    pub playthroughs: usize,
}

impl Default for PlaytestLimits {
    fn default() -> Self {
        Self {
            beats: 1_000_000,
            playthroughs: 4,
        }
    }
}

/// Plays a story without a player.
#[derive(Debug, Clone)]
pub struct PlaytestRunner {
    story: Arc<Story>,
    limits: PlaytestLimits,
}

/// A label.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct LabelRef {
    /// The scene's id.
    pub scene: String,
    /// The label's id.
    pub label: String,
}

/// One beat of a [`RouteReport`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RouteStep {
    /// The label it is in.
    #[serde(flatten)]
    pub label: LabelRef,
    /// 1-based line in the scene's file.
    pub line: u32,
    /// What the story stopped for.
    pub kind: BeatKind,
    /// Who speaks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// The text, or the target of a call.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The options that could be chosen, by index.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<usize, String>,
    /// The option chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<usize>,
}

/// What playing a scripted route gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RouteReport {
    /// Every beat on the way.
    pub steps: Vec<RouteStep>,
    /// Whether the story came to an end.
    pub finished: bool,
    /// The ending it came to.
    pub ending: Option<EndingInfo>,
    /// The story's variables at the end.
    pub vars: StoryVars,
    /// How many of the route's choices were used.
    pub used: usize,
    /// Why the route stopped before an end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
    /// Problems in the script that were passed over.
    pub notices: Vec<String>,
    /// `KRK-E005` when the story loops for ever.
    pub diagnostics: Vec<Diagnostic>,
}

/// What a sweep has found so far.
#[derive(Default)]
struct Found {
    /// The way to each ending, and the playthrough it takes.
    endings: BTreeMap<String, (Vec<usize>, usize)>,
    /// Beats that were shown, by index.
    visited: Vec<bool>,
    /// The last beats before the story just stops.
    silent: BTreeMap<usize, Location>,
    loops: BTreeMap<String, Diagnostic>,
    notices: BTreeSet<String>,
    states: usize,
}

/// How a sweep got to an ending.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EndingReport {
    /// The ending.
    #[serde(flatten)]
    pub ending: EndingInfo,
    /// Whether a playthrough came to it.
    pub reached: bool,
    /// The options to choose, to be passed as a route.
    pub route: Option<Vec<usize>>,
    /// 1 when a new player can reach it; more when it needs what earlier
    /// playthroughs leave in `persistent.*`.
    pub playthrough: Option<usize>,
}

/// What trying every option gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SweepReport {
    /// Every declared ending.
    pub endings: Vec<EndingReport>,
    /// Whether everything was tried; otherwise the limits stopped the sweep.
    pub complete: bool,
    /// How many beats the story has.
    pub beats: usize,
    /// How many of them some playthrough showed.
    pub beats_reached: usize,
    /// The labels with beats no playthrough showed: unless the sweep is
    /// `complete`, another one may.
    pub unreached: Vec<LabelRef>,
    /// Where the story just stops, without an ending.
    pub silent_ends: Vec<Location>,
    /// How many different menus were met.
    pub states: usize,
    /// Problems in the script that were passed over.
    pub notices: Vec<String>,
    /// `KRK-E005` where the story loops for ever.
    pub diagnostics: Vec<Diagnostic>,
}

impl SweepReport {
    /// Whether every ending was reached and nothing loops.
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty() && self.endings.iter().all(|ending| ending.reached)
    }
}

impl PlaytestRunner {
    /// A runner with the default limits.
    pub fn new(story: Arc<Story>) -> Self {
        Self::with_limits(story, PlaytestLimits::default())
    }

    /// A runner with these limits.
    pub fn with_limits(story: Arc<Story>, limits: PlaytestLimits) -> Self {
        Self { story, limits }
    }

    /// Plays from the start, choosing the options of `route` in turn. Calls
    /// return their mocks. The route may end at a menu: the report then ends
    /// with the menu's options.
    pub fn route(&self, route: &[usize]) -> RouteReport {
        let mut vm = Vm::new(Arc::clone(&self.story), PersistentStore::default());
        let mut report = RouteReport {
            steps: Vec::new(),
            finished: false,
            ending: None,
            vars: StoryVars::default(),
            used: 0,
            stopped: None,
            notices: Vec::new(),
            diagnostics: Vec::new(),
        };
        let mut passed = HashSet::new();
        let mut result = vm.start();
        for _ in 0..self.limits.beats {
            match result {
                Ok(transition) => report.notices.extend(transition.notices),
                Err(VmError::InfiniteLoop(at)) => {
                    report.diagnostics.push(self.endless(&at));
                    break;
                }
                Err(error) => {
                    report.stopped = Some(error.to_string());
                    break;
                }
            }
            if let Some(ended) = vm.ending() {
                report.finished = true;
                report.ending = ended.ending.clone().map(|id| EndingInfo {
                    id,
                    title: ended.title.clone(),
                });
                break;
            }
            let Some(op) = vm.at else { break };
            let mut step = self.step(op, &vm.view().beat);
            result = match &vm.view().beat {
                Beat::Choice(choice) => {
                    passed.clear();
                    step.options = choice
                        .options
                        .iter()
                        .filter(|option| option.enabled)
                        .map(|option| (option.index, plain(&option.runs)))
                        .collect();
                    let Some(index) = route.get(report.used).copied() else {
                        report.steps.push(step);
                        report.stopped = Some("the route ends at a menu".to_owned());
                        break;
                    };
                    step.chosen = Some(index);
                    report.used += 1;
                    vm.choose(index)
                }
                Beat::Call(call) => {
                    let (id, mock) = (call.id, self.story.mock_return(&call.target));
                    let mock = serde_json::to_value(mock).unwrap_or_default();
                    vm.resume_call(id, &mock)
                }
                _ => vm.step_advance(),
            };
            report.steps.push(step);
            if !passed.insert(digest(&self.story, op, &vm.session, &vm.persistent)) {
                report
                    .diagnostics
                    .push(self.endless(&self.story.location(op)));
                break;
            }
        }
        report.vars = vm.vars().clone();
        if report.finished && report.used < route.len() {
            let left = route.len() - report.used;
            report.notices.push(format!(
                "the story ended with {left} choices of the route left"
            ));
        }
        report
    }

    fn step(&self, op: usize, beat: &Beat) -> RouteStep {
        let (scene, label, ordinal) = self.story.beat_at(op);
        let beats = scene.beats().iter().find(|beats| beats.label == label);
        let info = beats.and_then(|beats| beats.beats.get(ordinal));
        let (speaker, text) = match beat {
            Beat::Line(line) => (
                line.speaker.as_ref().map(|speaker| speaker.name.clone()),
                plain(&line.runs),
            ),
            Beat::Call(call) => (None, call.target.clone()),
            Beat::Video(video) => (None, video.key.clone()),
            _ => (None, String::new()),
        };
        RouteStep {
            label: LabelRef {
                scene: scene.id.clone(),
                label: label.to_owned(),
            },
            line: self.story.location(op).line,
            kind: info.map_or(BeatKind::Wait, |info| info.kind),
            speaker,
            text,
            options: BTreeMap::new(),
            chosen: None,
        }
    }

    /// Tries every option of every menu. Endings that need something of an
    /// earlier playthrough are looked for by starting over with the profile a
    /// player has after reaching the others.
    pub fn sweep(&self) -> SweepReport {
        let story = &*self.story;
        let mut found = Found {
            visited: vec![false; story.beat_count()],
            ..Found::default()
        };
        let mut complete = true;
        let mut left = self.limits.beats;

        let vm = Vm::new(Arc::clone(&self.story), PersistentStore::default());
        let mut persistent = vm.persistent().scratch();
        let Ok(start) = vm.opening() else {
            return self.report(found, false);
        };
        for playthrough in 1..=self.limits.playthroughs {
            let mut routes = Vec::new();
            // Of a story with more ways than can be tried, the nearest ones say
            // little. The last beats go to what is further on.
            for (order, budget) in [
                (Order::Nearest, left - left / 4),
                (Order::Farthest, left / 4),
            ] {
                let (start, persistent) = (start.clone(), persistent.clone());
                let explorer = Explorer::new(story, start, persistent, None, order, budget);
                let (passed, all) = self.explore(explorer, &mut found, &mut routes);
                left = left.saturating_sub(passed);
                complete = all;
                if complete {
                    break;
                }
            }
            for (id, route) in &routes {
                let endings = &mut found.endings;
                endings
                    .entry(id.clone())
                    .or_insert_with(|| (route.clone(), playthrough));
            }
            if found.endings.len() == story.endings().len() || !complete {
                break;
            }
            let mut later = persistent.clone();
            for (_, route) in &routes {
                later = self.profile_after(route, later);
            }
            if later.vars == persistent.vars {
                break;
            }
            persistent = later.scratch();
        }
        self.report(found, complete)
    }

    /// Tries all that `explorer` does, and adds the way to every ending that
    /// `routes` does not have. How many beats it passed, and whether it got to
    /// everything.
    fn explore(
        &self,
        mut explorer: Explorer<'_>,
        found: &mut Found,
        routes: &mut Vec<(String, Vec<usize>)>,
    ) -> (usize, bool) {
        let mut complete = true;
        while let Some(trial) = explorer.next() {
            match trial.leg {
                Leg::Ended { view, last } => match view.ending {
                    Some(id) => {
                        if !routes.iter().any(|(ending, _)| *ending == id) {
                            routes.push((id, trial.route));
                        }
                    }
                    None => {
                        if let Some(last) = last {
                            found.silent.insert(last, self.story.location(last));
                        }
                    }
                },
                Leg::Loop(at) => {
                    found.loops.insert(at.to_string(), self.endless(&at));
                }
                Leg::MockLoop(at) => {
                    found.notices.insert(format!(
                        "{at}: with the mocked results the story loops here"
                    ));
                }
                Leg::Exhausted => complete = false,
                Leg::Choice { .. } | Leg::Found => {}
            }
        }
        for (visited, now) in found.visited.iter_mut().zip(&explorer.visited) {
            *visited |= now;
        }
        found.states += explorer.states();
        let passed = explorer.passed();
        found.notices.extend(explorer.notices);
        (passed, complete)
    }

    fn report(&self, found: Found, complete: bool) -> SweepReport {
        let story = &*self.story;
        let Found {
            endings,
            visited,
            silent,
            loops,
            notices,
            states,
        } = found;
        let mut labels: BTreeMap<LabelRef, bool> = BTreeMap::new();
        for (beat, visited) in story.program.beats.iter().zip(&visited) {
            let scene = story.program.scenes[beat.scene].clone();
            let label = LabelRef {
                scene,
                label: beat.label.clone(),
            };
            *labels.entry(label).or_default() |= visited;
        }
        let ending = |info: &EndingInfo| {
            let found = endings.get(&info.id);
            EndingReport {
                ending: info.clone(),
                reached: found.is_some(),
                route: found.map(|(route, _)| route.clone()),
                playthrough: found.map(|(_, playthrough)| *playthrough),
            }
        };
        SweepReport {
            endings: story.endings().iter().map(ending).collect(),
            complete,
            beats: visited.len(),
            beats_reached: visited.iter().filter(|visited| **visited).count(),
            unreached: labels
                .into_iter()
                .filter(|(_, visited)| !visited)
                .map(|(label, _)| label)
                .collect(),
            silent_ends: silent.into_values().collect(),
            states,
            notices: notices.into_iter().collect(),
            diagnostics: loops.into_values().collect(),
        }
    }

    /// The profile of a player who had `persistent` and then played `route`.
    fn profile_after(&self, route: &[usize], persistent: PersistentStore) -> PersistentStore {
        let story = &*self.story;
        let vm = Vm::new(Arc::clone(&self.story), persistent);
        let persistent = vm.persistent().clone();
        let Ok((session, mut pc)) = vm.opening() else {
            return persistent;
        };
        let mut walker = Walker {
            story,
            session,
            persistent,
            notices: Vec::new(),
        };
        let mut route = route.iter();
        while let Leg::Choice { op, options } = walker.walk(pc, &mut |_| false) {
            let Some(index) = route.next().filter(|index| options.contains(index)) else {
                break;
            };
            let Some(target) = story.option_target(op, *index) else {
                break;
            };
            pc = target;
        }
        walker.persistent
    }

    fn endless(&self, at: &Location) -> Diagnostic {
        let scene = self.story.project.scene_in(&at.file);
        let offset = scene.map_or(0, |scene| scene.offset(at.line, at.col));
        let line = scene.and_then(|scene| scene.source[offset..].lines().next());
        Diagnostic {
            code: Code::InfiniteLoop,
            severity: Code::InfiniteLoop.severity(),
            message: "from here the story repeats for ever: no choice leads out".to_owned(),
            file: at.file.clone(),
            line: at.line,
            col: at.col,
            span: Span::new(offset, offset + line.map_or(0, str::len)),
            help: Some("add a choice, a condition that ends the loop, or an `@ending`".to_owned()),
        }
    }
}
