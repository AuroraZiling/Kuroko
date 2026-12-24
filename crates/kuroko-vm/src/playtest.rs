//! Headless playtests.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::Arc,
};

use kuroko_project::BeatKind;
use kuroko_script::{Code, Diagnostic, Span, Value};
use serde::Serialize;

use crate::{
    compile::Op,
    error::{Location, VmError},
    explore::{Explorer, Leg, Order, Walker, digest},
    persistent::PersistentStore,
    reduce::{CALL_LIMIT, Chance, Session},
    story::{EndingInfo, Story},
    text::plain,
    vars::StoryVars,
    view::{Beat, Decision},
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
    /// What the call returned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returned: Option<serde_json::Value>,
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
    /// What every `@random` on the way gave, in turn.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<i64>,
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
    /// The way to each ending.
    endings: BTreeMap<String, Way>,
    /// Beats that were shown, by index.
    visited: Vec<bool>,
    /// The last beats before the story just stops.
    silent: BTreeMap<usize, Location>,
    loops: BTreeMap<String, Diagnostic>,
    notices: BTreeSet<String>,
    states: usize,
    /// Whether some `@random` has more results than were tried.
    partial: bool,
}

/// The way to an ending.
struct Way {
    /// The options chosen.
    route: Vec<usize>,
    /// See [`EndingReport::returns`].
    returns: Vec<Value>,
    /// See [`EndingReport::rolls`].
    rolls: Vec<i64>,
    playthrough: usize,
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
    /// What the calls on the way return, in turn, to be passed with the route.
    /// Those left out at the end return their mocks: mostly all of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub returns: Vec<Value>,
    /// What `@random` gives on the way, in turn, to be passed with the route.
    /// Those left out at the end give the lowest they can.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rolls: Vec<i64>,
    /// 1 when a new player can reach it; more when it needs what earlier
    /// playthroughs leave in `persistent.*`.
    pub playthrough: Option<usize>,
}

/// What trying every option gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SweepReport {
    /// Every declared ending.
    pub endings: Vec<EndingReport>,
    /// Whether everything was tried; otherwise the limits stopped the sweep, or
    /// a `@random` has more results than are tried, which `notices` then says.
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
    /// How many different menus, and calls and `@random`s with several results,
    /// were met.
    pub states: usize,
    /// How each scene that the gallery plays again went.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replays: Vec<ReplayReport>,
    /// Problems in the script that were passed over.
    pub notices: Vec<String>,
    /// `KRK-E005` where the story loops for ever.
    pub diagnostics: Vec<Diagnostic>,
}

/// What playing a replay of the manifest's gave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReplayReport {
    /// Its title.
    pub title: String,
    /// How many beats it can show.
    pub beats: usize,
    /// Why it cannot be read to its end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

impl SweepReport {
    /// Whether every ending was reached, nothing loops, and every replay comes
    /// to its end.
    pub fn passed(&self) -> bool {
        self.diagnostics.is_empty()
            && self.endings.iter().all(|ending| ending.reached)
            && self.replays.iter().all(|replay| replay.problem.is_none())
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

    /// Plays from the start, choosing the options of `route` in turn. The calls
    /// that return something return `returns` in turn, then their mocks, and
    /// `@random` gives `rolls` in turn, then the lowest it can. The route may end
    /// at a menu: the report then ends with the menu's options.
    pub fn route(
        &self,
        route: &[usize],
        returns: &[serde_json::Value],
        rolls: &[i64],
    ) -> RouteReport {
        let mut returns = returns.iter();
        let mut vm = Vm::new(Arc::clone(&self.story), PersistentStore::default());
        vm.chance = Chance::Given(rolls.iter().copied().collect());
        let unused = |vm: &Vm| match &vm.chance {
            Chance::Given(left) => left.len(),
            _ => 0,
        };
        let mut report = RouteReport {
            steps: Vec::new(),
            finished: false,
            ending: None,
            vars: StoryVars::default(),
            used: 0,
            rolls: Vec::new(),
            stopped: None,
            notices: Vec::new(),
            diagnostics: Vec::new(),
        };
        let mut passed = HashSet::new();
        let mut left = rolls.len();
        let mut result = vm.start();
        for _ in 0..self.limits.beats {
            if std::mem::replace(&mut left, unused(&vm)) > left {
                passed.clear();
            }
            match result {
                Ok(transition) => report.notices.extend(transition.notices),
                Err(VmError::InfiniteLoop(at)) => {
                    report.diagnostics.push(self.endless(&at));
                    break;
                }
                Err(VmError::TooDeep(at)) => {
                    report.diagnostics.push(self.too_deep(&at));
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
                    let id = call.id;
                    if let Some(mock) = self.story.mock_return(&call.target) {
                        if returns.len() > 0 {
                            passed.clear();
                        }
                        let given = returns.next().cloned();
                        step.returned = given.or_else(|| serde_json::to_value(mock).ok());
                    }
                    let result = step.returned.clone().unwrap_or_default();
                    vm.resume_call(id, &result)
                }
                _ => vm.step_advance(),
            };
            report.steps.push(step);
            let point = digest(&self.story, op, &vm.session, &vm.persistent);
            if result.is_ok() && !passed.insert(point) {
                report
                    .diagnostics
                    .push(self.endless(&self.story.location(op)));
                break;
            }
        }
        report.vars = vm.vars().clone();
        let decisions = vm.decisions.iter();
        report.rolls = decisions
            .filter_map(|decision| match decision {
                Decision::Random(result) => Some(*result),
                _ => None,
            })
            .collect();
        if report.finished && report.used < route.len() {
            let left = route.len() - report.used;
            report.notices.push(format!(
                "the story ended with {left} choices of the route left"
            ));
        }
        if report.finished && returns.len() > 0 {
            let left = returns.len();
            report.notices.push(format!(
                "the story ended with {left} results for calls left"
            ));
        }
        if report.finished && unused(&vm) > 0 {
            let left = unused(&vm);
            report.notices.push(format!(
                "the story ended with {left} results for `@random` left"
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
            returned: None,
        }
    }

    /// Tries every option of every menu, and every result of every call and every
    /// `@random` that decides something. Endings that need something of an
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
        let Ok(start) = vm.opening(0) else {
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
                found.endings.entry(id.clone()).or_insert_with(|| {
                    let played = self.replay(route, persistent.clone());
                    Way {
                        route: chosen(route),
                        returns: played.returned,
                        rolls: played.rolls,
                        playthrough,
                    }
                });
            }
            if found.endings.len() == story.endings().len() || !complete {
                break;
            }
            let mut later = persistent.clone();
            for (_, route) in &routes {
                later = self.replay(route, later).persistent;
            }
            if later.vars == persistent.vars {
                break;
            }
            persistent = later.scratch();
        }
        let complete = complete && !found.partial;
        self.report(found, complete)
    }

    /// Plays every scene that the gallery plays again, trying all of its options.
    pub fn replays(&self) -> Vec<ReplayReport> {
        let replays = self.story.project.manifest.replays.iter().enumerate();
        let played = replays.map(|(at, replay)| {
            let report = |beats, problem| ReplayReport {
                title: replay.title.clone(),
                beats,
                problem,
            };
            let Some(story) = self.story.replay(at) else {
                let (first, last) = (replay.start(), replay.end());
                let problem = format!("no way leads from `{first}` to `{last}`");
                return report(0, Some(problem));
            };
            let runner = Self::with_limits(Arc::new(story), self.limits);
            let (story, limit) = (&*runner.story, self.limits.beats);
            let vm = Vm::new(Arc::clone(&runner.story), PersistentStore::default());
            let start = match vm.opening(0) {
                Ok(start) => start,
                Err(error) => return report(0, Some(error.to_string())),
            };
            let profile = vm.persistent().clone();
            let mut explorer = Explorer::new(story, start, profile, None, Order::Nearest, limit);
            let (mut over, mut problem) = (false, None);
            while let Some(trial) = explorer.next() {
                match trial.leg {
                    Leg::Ended { .. } => over = true,
                    Leg::Loop(at) => problem = Some(VmError::InfiniteLoop(at).to_string()),
                    Leg::TooDeep(at) => problem = Some(VmError::TooDeep(at).to_string()),
                    _ => {}
                }
            }
            if !over && problem.is_none() {
                problem = Some("it does not come to its end".to_owned());
            }
            let shown = explorer.visited.iter().filter(|shown| **shown);
            report(shown.count(), problem)
        });
        played.collect()
    }

    /// Tries all that `explorer` does, and adds the way to every ending that
    /// `routes` does not have. How many beats it passed, and whether it got to
    /// everything.
    fn explore(
        &self,
        mut explorer: Explorer<'_>,
        found: &mut Found,
        routes: &mut Vec<(String, Vec<Decision>)>,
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
                Leg::TooDeep(at) => {
                    found.loops.insert(at.to_string(), self.too_deep(&at));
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
        found.partial |= explorer.partial;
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
            mut notices,
            states,
            partial: _,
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
        let unreached: Vec<_> = labels
            .into_iter()
            .filter(|(_, visited)| !visited)
            .map(|(label, _)| label)
            .collect();
        if !unreached.is_empty() || endings.len() < story.endings().len() {
            notices.extend(self.one_result(&visited));
        }
        let ending = |info: &EndingInfo| {
            let found = endings.get(&info.id);
            EndingReport {
                ending: info.clone(),
                reached: found.is_some(),
                route: found.map(|way| way.route.clone()),
                returns: found.map(|way| way.returns.clone()).unwrap_or_default(),
                rolls: found.map(|way| way.rolls.clone()).unwrap_or_default(),
                playthrough: found.map(|way| way.playthrough),
            }
        };
        SweepReport {
            endings: story.endings().iter().map(ending).collect(),
            complete,
            beats: visited.len(),
            beats_reached: visited.iter().filter(|visited| **visited).count(),
            unreached,
            silent_ends: silent.into_values().collect(),
            states,
            replays: self.replays(),
            notices: notices.into_iter().collect(),
            diagnostics: loops.into_values().collect(),
        }
    }

    /// Says which calls had just their mock to return though the story goes by
    /// their results: what was not reached may be behind another one.
    fn one_result(&self, visited: &[bool]) -> impl Iterator<Item = String> {
        let story = &*self.story;
        let calls = story.program.ops.iter().enumerate().filter_map(|(at, op)| {
            let Op::Beat { beat, .. } = op else {
                return None;
            };
            let call = story.deciding_call(at).filter(|_| visited[*beat])?;
            story.returns_to_try(at).is_empty().then_some(&call.target)
        });
        calls.map(|target| {
            format!(
                "the story goes by what `{target}` returns, and only its `mock_return` was tried: \
                 name others in its `other_mock_returns`"
            )
        })
    }

    /// Plays `route` as a player who has `persistent`, up to its end.
    fn replay(&self, route: &[Decision], persistent: PersistentStore) -> Walker<'_> {
        let vm = Vm::new(Arc::clone(&self.story), persistent);
        let persistent = vm.persistent().clone();
        let Ok((session, mut pc)) = vm.opening(0) else {
            return Walker::new(&self.story, Session::default(), persistent);
        };
        let mut walker = Walker::new(&self.story, session, persistent);
        let mut route = route.iter();
        while let Leg::Choice { op, options } = walker.walk(pc, &mut |_| false) {
            let next = route.next().filter(|next| match next {
                Decision::Choice(_) => options.contains(next),
                Decision::Call(_) | Decision::Random(_) => true,
            });
            let Some(next) = next.and_then(|next| walker.decide(op, next)) else {
                break;
            };
            pc = next;
        }
        walker
    }

    fn endless(&self, at: &Location) -> Diagnostic {
        let message = "from here the story repeats for ever: no choice leads out";
        let help = "add a choice, a condition that ends the loop, or an `@ending`";
        self.stuck(at, message, help)
    }

    fn too_deep(&self, at: &Location) -> Diagnostic {
        let message = format!("more than {CALL_LIMIT} calls wait here for one another to be over");
        let help = "go there with `@jump`, or let the label `@return` before it calls again";
        self.stuck(at, &message, help)
    }

    fn stuck(&self, at: &Location, message: &str, help: &str) -> Diagnostic {
        let scene = self.story.project.scene_in(&at.file);
        let offset = scene.map_or(0, |scene| scene.offset(at.line, at.col));
        let line = scene.and_then(|scene| scene.source[offset..].lines().next());
        Diagnostic {
            code: Code::InfiniteLoop,
            severity: Code::InfiniteLoop.severity(),
            message: message.to_owned(),
            file: at.file.clone(),
            line: at.line,
            col: at.col,
            span: Span::new(offset, offset + line.map_or(0, str::len)),
            help: Some(help.to_owned()),
        }
    }
}

/// The options chosen in `route`.
fn chosen(route: &[Decision]) -> Vec<usize> {
    let options = route.iter().filter_map(|decision| match decision {
        Decision::Choice(option) => Some(*option),
        Decision::Call(_) | Decision::Random(_) => None,
    });
    options.collect()
}
