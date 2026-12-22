//! Going to any beat of the script: Studio's cursor-as-preview.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use kuroko_project::{BeatAnchor, MatchLevel};
use serde::Serialize;

use crate::{
    compile::{Op, StopOp},
    error::VmError,
    explore::{Explorer, Leg, Walker},
    persistent::PersistentStore,
    reduce::{Reducer, Session, Staging, Stop},
    story::Story,
    view::{Beat, Decision, Transition},
    vm::{BACKLOG_LIMIT, Checkpoint, Vm},
};

/// How many beats are tried in search of a playthrough that leads to the
/// target; large enough for any story short of a combinatorial one, and done
/// within a moment.
const SEARCH_BUDGET: usize = 50_000;

/// What jumping to a beat gave.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JumpOutcome {
    /// The beat, shown at once.
    #[serde(flatten)]
    pub transition: Transition,
    /// How the anchor was found in the script.
    pub level: MatchLevel,
    /// Whether a player can get here in this state. Otherwise the way there
    /// takes branches whose conditions do not hold.
    pub exact: bool,
}

/// The way to a beat, up to where it is entered.
struct Way {
    before: Session,
    history: VecDeque<Checkpoint>,
    decisions: Vec<Decision>,
    persistent: PersistentStore,
}

impl Way {
    fn pass(&mut self, op: usize, before: Session, beat: &Beat) {
        if beat.is_kept() {
            let decisions = self.decisions.len();
            self.history.push_back(Checkpoint {
                op,
                before,
                decisions,
            });
            if self.history.len() > BACKLOG_LIMIT {
                self.history.pop_front();
            }
        }
    }
}

impl Vm {
    /// Shows the beat at `anchor` as it settles after playing from the start:
    /// the shortest playthrough that leads there, with calls returning their
    /// mocks. The player's profile stays as it is.
    pub fn jump_to_anchor(&mut self, anchor: &BeatAnchor) -> Result<JumpOutcome, VmError> {
        let story = Arc::clone(&self.story);
        let gone = || VmError::UnknownAnchor(format!("{}#{}", anchor.scene, anchor.label));
        let found = story.project.find_beat(anchor).ok_or_else(gone)?;
        let (scene, label) = (&found.scene, &found.label);
        let target = story.program.beat(scene, label, found.ordinal.unwrap_or(0));
        let target = target.ok_or_else(gone)?;

        let start = self.opening()?;
        let way = Way {
            before: start.0.clone(),
            history: VecDeque::new(),
            decisions: Vec::new(),
            persistent: self.persistent.scratch(),
        };
        let route = search(&story, start.clone(), self.persistent.scratch(), target);
        let exact = route.is_some();
        let way = match route {
            Some(route) => replay(&story, way, start.1, target, route)?,
            None => {
                let from_label = || path(&story, story.program.label(scene, label)?, target);
                let path = path(&story, start.1, target).or_else(from_label);
                force(&story, way, &path.unwrap_or_default())
            }
        };

        // Looking at a beat unlocks nothing.
        let profile = std::mem::replace(&mut self.persistent, way.persistent);
        let settled = self.settle(target, way.before, way.history, way.decisions);
        self.persistent = profile;
        let mut transition = settled?;
        self.view.seen = self
            .at
            .is_some_and(|op| self.persistent.seen_beats.contains(&story.seen_key(op)));
        transition.view.seen = self.view.seen;
        Ok(JumpOutcome {
            transition,
            level: found.level,
            exact,
        })
    }
}

/// The options to choose on the shortest playthrough to `target`.
fn search(
    story: &Story,
    start: (Session, usize),
    persistent: PersistentStore,
    target: usize,
) -> Option<Vec<usize>> {
    let mut explorer = Explorer::new(story, start, persistent, Some(target), SEARCH_BUDGET);
    while let Some(trial) = explorer.next() {
        match trial.leg {
            Leg::Found => return Some(trial.route),
            Leg::Exhausted => return None,
            _ => {}
        }
    }
    None
}

/// Plays `route` from `pc` up to `target`.
fn replay(
    story: &Story,
    mut way: Way,
    mut pc: usize,
    target: usize,
    route: Vec<usize>,
) -> Result<Way, VmError> {
    let mut route = route.into_iter();
    loop {
        let stop =
            Reducer::new(story, &mut way.before, &mut way.persistent, Staging::Settle).run(pc)?;
        let Stop::Beat { op, before, beat } = stop else {
            return Err(VmError::UnknownAnchor("the end of the story".to_owned()));
        };
        if op == target {
            way.before = before;
            return Ok(way);
        }
        way.pass(op, before, &beat);
        pc = match (&beat, &story.program.ops[op]) {
            (
                Beat::Choice(_),
                Op::Beat {
                    stop: StopOp::Choice { options, end },
                    ..
                },
            ) => match route.next() {
                Some(index) => {
                    way.decisions.push(Decision::Choice(index));
                    options[index].target
                }
                None => *end,
            },
            _ => {
                return_mock(story, &mut way, op);
                op + 1
            }
        };
    }
}

/// Applies the ops of `path`, whatever the conditions on it say, up to its last.
fn force(story: &Story, mut way: Way, path: &[usize]) -> Way {
    for step in path.windows(2) {
        let [op, next] = *step else { continue };
        let mut reducer =
            Reducer::new(story, &mut way.before, &mut way.persistent, Staging::Settle);
        let Some((before, beat)) = reducer.stop_at(op) else {
            reducer.apply(op);
            continue;
        };
        way.pass(op, before, &beat);
        if let Op::Beat {
            stop: StopOp::Choice { options, .. },
            ..
        } = &story.program.ops[op]
            && let Some(index) = options.iter().position(|option| option.target == next)
        {
            way.decisions.push(Decision::Choice(index));
        }
        return_mock(story, &mut way, op);
    }
    way
}

fn return_mock(story: &Story, way: &mut Way, op: usize) {
    let Op::Beat {
        stop: StopOp::Call(call),
        ..
    } = &story.program.ops[op]
    else {
        return;
    };
    way.decisions
        .push(Decision::Call(story.mock_return(&call.target)));
    let (session, persistent) = (
        std::mem::take(&mut way.before),
        std::mem::take(&mut way.persistent),
    );
    let mut walker = Walker {
        story,
        session,
        persistent,
        notices: Vec::new(),
    };
    walker.bind_mock(op);
    (way.before, way.persistent) = (walker.session, walker.persistent);
}

/// The shortest way through the ops from `start` to `target`, conditions left aside.
fn path(story: &Story, start: usize, target: usize) -> Option<Vec<usize>> {
    let mut came_from = HashMap::from([(start, start)]);
    let mut queue = VecDeque::from([start]);
    while let Some(op) = queue.pop_front() {
        if op == target {
            let mut path = vec![target];
            let mut at = target;
            while at != start {
                at = came_from[&at];
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        let next = match &story.program.ops[op] {
            Op::Goto(to) => vec![*to],
            Op::Branch { otherwise, .. } => vec![op + 1, *otherwise],
            Op::Dangling(_) | Op::Ending { .. } | Op::End => Vec::new(),
            Op::Beat {
                stop: StopOp::Choice { options, end },
                ..
            } => options
                .iter()
                .map(|option| option.target)
                .chain([*end])
                .collect(),
            Op::Beat { .. } | Op::Stage(_) | Op::Set { .. } => vec![op + 1],
        };
        for next in next {
            came_from.entry(next).or_insert_with(|| {
                queue.push_back(next);
                op
            });
        }
    }
    None
}
