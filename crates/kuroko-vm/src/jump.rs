//! Going to any beat of the script, and staying there while it is edited:
//! Studio's cursor-as-preview.

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use kuroko_project::{BeatAnchor, MatchLevel};
use kuroko_script::ast::AssignOp;
use serde::Serialize;

use crate::{
    SaveInfo,
    compile::{Op, StopOp},
    error::VmError,
    explore::{Explorer, Leg, Order, Walker},
    persistent::PersistentStore,
    reduce::{Reducer, Session, Staging, Stop},
    story::Story,
    view::{Beat, Decision, Transition},
    vm::{BACKLOG_LIMIT, Checkpoint, Vm},
};

/// How many beats are tried in each [`Order`] in search of a playthrough that
/// leads to the target: enough for any story short of a combinatorial one, and
/// done within a moment.
const SEARCH_BUDGET: usize = 50_000;

/// What jumping to a beat, or staying at it in an edited story, gave.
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
    /// mocks unless only another result does. The player's profile stays as it
    /// is.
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

    /// Goes on with an edited `story` at the current beat, as Studio does
    /// after every change: what was decided so far is played through it again,
    /// so that changes before the beat show too. Where that no longer leads to
    /// the beat, the state stays as it was and the outcome is not `exact`. A
    /// story that has not started stays so.
    pub fn reload(&mut self, story: Arc<Story>) -> Result<Option<JumpOutcome>, VmError> {
        let slot = self.save(SaveInfo::default()).ok();
        let mut fresh = Self::new(story, self.persistent.clone());
        // The audio layer goes on from what plays now.
        fresh.session.stage = self.session.stage.clone();
        let outcome = slot.map(|slot| {
            let loaded = fresh.load(&slot)?;
            let way = fresh.at.and_then(|op| {
                let pass = self.passes();
                retrace(&fresh, op, &slot.decisions, pass)
            });
            let exact = way.is_some();
            let transition = match (way, fresh.at) {
                (Some(way), Some(op)) => {
                    fresh.session.stage = self.session.stage.clone();
                    fresh.settle(op, way.before, way.history, way.decisions)?
                }
                _ => loaded.transition,
            };
            Ok(JumpOutcome {
                transition,
                level: loaded.level,
                exact,
            })
        });
        let outcome = outcome.transpose()?;
        // It is the same playthrough, wherever the player has been in it.
        fresh.persistent.counted = self.persistent.counted.clone();
        *self = fresh;
        Ok(outcome)
    }

    /// How often the beat that is saved was met since the last decision: more
    /// than once in a loop.
    fn passes(&self) -> usize {
        let Some(current) = self.history.back() else {
            return 1;
        };
        let same =
            |other: &&Checkpoint| other.op == current.op && other.decisions == current.decisions;
        self.history.iter().filter(same).count()
    }
}

/// Plays `decisions` from the start of the story up to the `pass`th time
/// `target` is met after them; `None` where they lead elsewhere.
fn retrace(vm: &Vm, target: usize, decisions: &[Decision], mut pass: usize) -> Option<Way> {
    let story = &*vm.story;
    let (before, mut pc) = vm.opening().ok()?;
    let mut way = Way {
        before,
        history: VecDeque::new(),
        decisions: Vec::new(),
        persistent: vm.persistent.scratch(),
    };
    let mut left = decisions.iter();
    for _ in 0..SEARCH_BUDGET {
        let mut reducer =
            Reducer::new(story, &mut way.before, &mut way.persistent, Staging::Settle);
        let Stop::Beat { op, before, beat } = reducer.run(pc).ok()? else {
            return None;
        };
        if op == target && left.len() == 0 {
            pass -= 1;
            if pass == 0 {
                way.before = before;
                return Some(way);
            }
        }
        way.pass(op, before, &beat);
        pc = match &beat {
            Beat::Choice(choice) => {
                let decision = left.next()?;
                let Decision::Choice(index) = decision else {
                    return None;
                };
                let mut options = choice.options.iter();
                options.find(|option| option.index == *index && option.enabled)?;
                way.decisions.push(decision.clone());
                story.option_target(op, *index)?
            }
            Beat::Call(_) => {
                let decision = left.next()?;
                let Decision::Call(value) = decision else {
                    return None;
                };
                way.decisions.push(decision.clone());
                if let Op::Beat {
                    stop: StopOp::Call(call),
                    ..
                } = &story.program.ops[op]
                    && let (Some(var), Some(value)) = (&call.bind, value)
                {
                    Reducer::new(story, &mut way.before, &mut way.persistent, Staging::Settle)
                        .assign(var, AssignOp::Set, value.clone(), op);
                }
                op + 1
            }
            _ => op + 1,
        };
    }
    None
}

/// What to decide on the shortest playthrough to `target`; where there is too
/// much to try it all, on one that leads there.
fn search(
    story: &Story,
    start: (Session, usize),
    persistent: PersistentStore,
    target: usize,
) -> Option<Vec<Decision>> {
    for order in [Order::Nearest, Order::Farthest] {
        let (start, persistent) = (start.clone(), persistent.clone());
        let target = Some(target);
        let mut explorer = Explorer::new(story, start, persistent, target, order, SEARCH_BUDGET);
        loop {
            let trial = explorer.next()?;
            match trial.leg {
                Leg::Found => return Some(trial.route),
                Leg::Exhausted => break,
                _ => {}
            }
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
    route: Vec<Decision>,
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
                    stop: StopOp::Choice { end, .. },
                    ..
                },
            ) => {
                let next = route.next();
                next.and_then(|next| decide(story, &mut way, op, next))
                    .unwrap_or(*end)
            }
            (Beat::Call(call), _) => {
                let decided = !story.returns_to_try(op).is_empty();
                let decided = decided.then(|| route.next()).flatten();
                let decided =
                    decided.unwrap_or_else(|| Decision::Call(story.mock_return(&call.target)));
                decide(story, &mut way, op, decided).unwrap_or(op + 1)
            }
            _ => op + 1,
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
        let Op::Beat { stop, .. } = &story.program.ops[op] else {
            continue;
        };
        let decision = match stop {
            StopOp::Choice { options, .. } => {
                let chosen = options.iter().position(|option| option.target == next);
                chosen.map(Decision::Choice)
            }
            StopOp::Call(call) => Some(Decision::Call(story.mock_return(&call.target))),
            _ => None,
        };
        if let Some(decision) = decision {
            decide(story, &mut way, op, decision);
        }
    }
    way
}

/// Decides something on the way: where the story goes on.
fn decide(story: &Story, way: &mut Way, op: usize, decision: Decision) -> Option<usize> {
    let session = std::mem::take(&mut way.before);
    let persistent = std::mem::take(&mut way.persistent);
    let mut walker = Walker::new(story, session, persistent);
    let next = walker.decide(op, &decision);
    (way.before, way.persistent) = (walker.session, walker.persistent);
    way.decisions.push(decision);
    next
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
        story.program.successors(op, &mut |next| {
            came_from.entry(next).or_insert_with(|| {
                queue.push_back(next);
                op
            });
        });
    }
    None
}
