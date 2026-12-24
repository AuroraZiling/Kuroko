//! Trying out where the story can go.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
};

use kuroko_project::LOCAL_PREFIX;
use kuroko_script::{Value, ast::AssignOp};

use crate::{
    compile::{Op, StopOp},
    error::{Location, VmError},
    persistent::PersistentStore,
    reduce::{Chance, Reducer, Session, Staging, Stop, lookup},
    story::Story,
    view::{Beat, Decision, EndedView},
};

/// Beats without a decision after which a stretch counts as endless even
/// though its state keeps changing.
const LEG_LIMIT: usize = 100_000;

/// Identifies a point of the story: from equal ones it goes on equally, since
/// neither the stage nor the variables that are left out have a say in the flow.
pub(crate) fn digest(
    story: &Story,
    op: usize,
    session: &Session,
    persistent: &PersistentStore,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    op.hash(&mut hasher);
    let influence = story.influence();
    for path in influence.at(op) {
        hash(lookup(session, persistent, path), &mut hasher);
    }
    // And equal are the calls to go back to, with what is local there.
    for frame in &session.frames {
        frame.call.hash(&mut hasher);
        let locals = influence.at(frame.call + 1);
        for name in locals.filter_map(|path| path.strip_prefix(LOCAL_PREFIX)) {
            hash(frame.locals.get(name), &mut hasher);
        }
    }
    hasher.finish()
}

fn hash(value: Option<&Value>, hasher: &mut DefaultHasher) {
    let Some(value) = value else {
        return 0u8.hash(hasher);
    };
    std::mem::discriminant(value).hash(hasher);
    match value {
        Value::Bool(b) => b.hash(hasher),
        Value::Int(i) => i.hash(hasher),
        Value::Float(f) => f.to_bits().hash(hasher),
        Value::String(s) => s.hash(hasher),
        Value::List(items) => {
            items.len().hash(hasher);
            items.iter().for_each(|item| hash(Some(item), hasher));
        }
    }
}

/// Where a stretch of story without a decision led.
#[derive(Debug)]
pub(crate) enum Leg {
    /// To a menu, with the options that can be chosen; or to a call or a
    /// `@random` that has several results to try.
    Choice { op: usize, options: Vec<Decision> },
    /// To the end; `op` is the last beat before it.
    Ended {
        view: EndedView,
        last: Option<usize>,
    },
    /// Into a loop no player gets out of.
    Loop(Location),
    /// Into a loop the mocked results of calls never leave.
    MockLoop(Location),
    /// Into labels that call one another without coming back.
    TooDeep(Location),
    /// To the beat it was looking for.
    Found,
    /// Beyond the budget.
    Exhausted,
}

/// Follows the story from `pc` to the next decision. Calls that decide nothing,
/// or have nothing else to return, return their mocks; and a `@random` that
/// decides nothing gives the lowest it can.
pub(crate) struct Walker<'a> {
    pub(crate) story: &'a Story,
    pub(crate) session: Session,
    pub(crate) persistent: PersistentStore,
    pub(crate) notices: Vec<String>,
    /// What the calls on the way returned, in turn, up to the last that did not
    /// return its mock. The mocks after it are in `mocks`.
    pub(crate) returned: Vec<Value>,
    mocks: Vec<Value>,
    /// What every `@random` on the way gave, in turn, up to the last that did
    /// not give the lowest it can. Those after it are in `lowest`.
    pub(crate) rolls: Vec<i64>,
    lowest: Vec<i64>,
    /// Whether some `@random` has more results than are tried.
    pub(crate) partial: bool,
}

impl<'a> Walker<'a> {
    pub(crate) fn new(story: &'a Story, session: Session, persistent: PersistentStore) -> Self {
        Self {
            story,
            session,
            persistent,
            notices: Vec::new(),
            returned: Vec::new(),
            mocks: Vec::new(),
            rolls: Vec::new(),
            lowest: Vec::new(),
            partial: false,
        }
    }

    fn reducer(&mut self) -> Reducer<'_> {
        let (session, persistent) = (&mut self.session, &mut self.persistent);
        Reducer::new(self.story, session, persistent, Staging::Ignore).with_chance(Chance::Ask)
    }

    pub(crate) fn walk(&mut self, mut pc: usize, visit: &mut dyn FnMut(usize) -> bool) -> Leg {
        let story = self.story;
        let mut passed = HashSet::new();
        let mut called = false;
        let mut last = None;
        for _ in 0..LEG_LIMIT {
            let mut reducer = self.reducer();
            let stop = reducer.run(pc);
            let mut notices = std::mem::take(&mut reducer.notices);
            self.notices.append(&mut notices);
            let (op, beat) = match stop {
                Err(VmError::InfiniteLoop(at)) => return Leg::Loop(at),
                Err(VmError::TooDeep(at)) => return Leg::TooDeep(at),
                Err(_) => return Leg::Exhausted,
                Ok(Stop::Ended(view)) => return Leg::Ended { view, last },
                Ok(Stop::Beat { op, beat, .. }) => (op, beat),
                Ok(Stop::Roll { op, low, high }) => {
                    let results = story.rolls_to_try(op, low, high);
                    if results.is_empty() {
                        if !passed.insert(digest(story, op, &self.session, &self.persistent)) {
                            return Leg::Loop(story.location(op));
                        }
                        self.decide(op, &Decision::Random(low));
                        pc = op + 1;
                        continue;
                    }
                    if high.abs_diff(low) >= results.len() as u64 {
                        self.partial = true;
                        self.notices.push(format!(
                            "{}: only {} of the numbers from {low} to {high} were tried",
                            story.location(op),
                            results.len()
                        ));
                    }
                    let options = results.into_iter().map(Decision::Random).collect();
                    return Leg::Choice { op, options };
                }
            };
            if visit(op) {
                return Leg::Found;
            }
            if let Beat::Choice(choice) = beat {
                let options = choice.options.iter().filter(|option| option.enabled);
                let options = options.map(|option| Decision::Choice(option.index));
                let options = options.collect();
                return Leg::Choice { op, options };
            }
            if matches!(beat, Beat::Call(_)) {
                let returns = story.returns_to_try(op);
                if !returns.is_empty() {
                    let options = returns.into_iter().map(|value| Decision::Call(Some(value)));
                    let options = options.collect();
                    return Leg::Choice { op, options };
                }
            }
            if !passed.insert(digest(story, op, &self.session, &self.persistent)) {
                let at = story.location(op);
                return if called {
                    Leg::MockLoop(at)
                } else {
                    Leg::Loop(at)
                };
            }
            if let Beat::Call(call) = beat {
                called = true;
                self.decide(op, &Decision::Call(story.mock_return(&call.target)));
            }
            last = Some(op);
            pc = op + 1;
        }
        last.map_or(Leg::Exhausted, |op| Leg::Loop(story.location(op)))
    }

    /// Does what the player does at `op`: where the story goes on. `None` when
    /// that is not what `op` asks for.
    pub(crate) fn decide(&mut self, op: usize, decision: &Decision) -> Option<usize> {
        match decision {
            Decision::Choice(option) => self.story.option_target(op, *option),
            Decision::Call(result) => {
                let Op::Beat {
                    stop: StopOp::Call(call),
                    ..
                } = &self.story.program.ops[op]
                else {
                    return None;
                };
                let Some(value) = result else {
                    return Some(op + 1);
                };
                self.mocks.push(value.clone());
                if self.story.mock_return(&call.target).as_ref() != Some(value) {
                    self.returned.append(&mut self.mocks);
                }
                if let Some(var) = &call.bind {
                    let var = var.clone();
                    self.reducer()
                        .assign(&var, AssignOp::Set, value.clone(), op);
                }
                Some(op + 1)
            }
            Decision::Random(result) => {
                let mut reducer = self.reducer();
                let (low, _) = reducer.range(op)?;
                reducer.decide_roll(op, *result);
                self.lowest.push(*result);
                if *result != low {
                    self.rolls.append(&mut self.lowest);
                }
                Some(op + 1)
            }
        }
    }
}

/// A menu, or a call or a `@random` with several results, waiting to be tried
/// out.
struct Node {
    /// The one before it and the option taken there.
    parent: Option<(usize, usize)>,
    op: usize,
    options: Vec<Decision>,
    session: Session,
    persistent: PersistentStore,
}

/// Which menu is tried next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// The nearest one, so that the first route found is the shortest. Calls
    /// return something else than their mocks, and `@random` gives something else
    /// than the lowest, only when nothing is left to try without that, so that a
    /// route has it only if it takes that.
    Nearest,
    /// For stories with more ways than can be tried: to the end first, then
    /// every option there was on the way, then on from each of those to the end,
    /// for what it decides later.
    Farthest,
}

/// Tries every option of every menu and every result of every call and
/// `@random`, skipping points it has already been to.
pub(crate) struct Explorer<'a> {
    story: &'a Story,
    nodes: Vec<Node>,
    queue: VecDeque<(usize, usize)>,
    /// What is tried when the queue is empty.
    later: VecDeque<(usize, usize)>,
    seen: HashSet<u64>,
    /// Beats seen on the way, by index.
    pub(crate) visited: Vec<bool>,
    /// The beat to stop at.
    target: Option<usize>,
    order: Order,
    /// How often each option of each menu was tried.
    taken: HashMap<(usize, usize), usize>,
    /// How many more beats may be passed.
    budget: usize,
    passed: usize,
    /// Whether some `@random` has more results than were tried.
    pub(crate) partial: bool,
    pub(crate) notices: Vec<String>,
    start: Option<(Session, usize)>,
    persistent: PersistentStore,
}

/// A tried stretch: where it led, and what was decided until then.
pub(crate) struct Trial {
    pub(crate) leg: Leg,
    pub(crate) route: Vec<Decision>,
}

impl<'a> Explorer<'a> {
    pub(crate) fn new(
        story: &'a Story,
        start: (Session, usize),
        persistent: PersistentStore,
        target: Option<usize>,
        order: Order,
        budget: usize,
    ) -> Self {
        Self {
            story,
            nodes: Vec::new(),
            queue: VecDeque::new(),
            later: VecDeque::new(),
            seen: HashSet::new(),
            visited: vec![false; story.program.beats.len()],
            target,
            order,
            taken: HashMap::new(),
            budget,
            passed: 0,
            partial: false,
            notices: Vec::new(),
            start: Some(start),
            persistent,
        }
    }

    /// How many different menus, and calls and `@random`s with several results,
    /// were met.
    pub(crate) fn states(&self) -> usize {
        self.nodes.len()
    }

    /// How many beats were passed.
    pub(crate) fn passed(&self) -> usize {
        self.passed
    }

    /// Tries the next stretch; `None` once there is none left.
    pub(crate) fn next(&mut self) -> Option<Trial> {
        let mut first = true;
        let story = self.story;
        let (parent, mut walker, pc) = match self.start.take() {
            Some((session, pc)) => {
                let walker = Walker::new(story, session, self.persistent.clone());
                (None, walker, pc)
            }
            None => {
                let next = self.queue.pop_front();
                let (node, option) = next.or_else(|| self.later.pop_front())?;
                let Node {
                    op,
                    options,
                    session,
                    persistent,
                    ..
                } = &self.nodes[node];
                let decision = &options[option];
                let taken = self.taken.entry((*op, number(option, decision)));
                let taken = taken.or_default();
                first = *taken == 0;
                *taken += 1;
                let mut walker = Walker::new(story, session.clone(), persistent.clone());
                let pc = walker.decide(*op, decision)?;
                (Some((node, option)), walker, pc)
            }
        };
        let route = self.route(parent);
        if self.budget == 0 {
            self.queue.clear();
            self.later.clear();
            return Some(Trial {
                leg: Leg::Exhausted,
                route,
            });
        }
        let mut new = false;
        let leg = walker.walk(pc, &mut |op| {
            if let Op::Beat { beat, .. } = &story.program.ops[op] {
                new |= !std::mem::replace(&mut self.visited[*beat], true);
            }
            self.budget = self.budget.saturating_sub(1);
            self.passed += 1;
            self.target == Some(op)
        });
        self.notices.append(&mut walker.notices);
        self.partial |= walker.partial;
        let Walker {
            session,
            persistent,
            ..
        } = walker;
        if let Leg::Choice { op, options } = &leg
            && self.seen.insert(digest(story, *op, &session, &persistent))
        {
            let node = self.nodes.len();
            let mut tried: Vec<usize> = (0..options.len()).collect();
            if self.order == Order::Nearest && !matches!(options[0], Decision::Choice(_)) {
                let others = tried.split_off(1).into_iter();
                self.later.extend(others.map(|option| (node, option)));
            }
            if self.order == Order::Farthest && (new || !first) {
                let taken = |option: usize| {
                    let taken = self.taken.get(&(*op, number(option, &options[option])));
                    taken.copied().unwrap_or(0)
                };
                tried.sort_by_key(|option| taken(*option));
                self.queue.push_front((node, tried.remove(0)));
            }
            self.queue
                .extend(tried.into_iter().map(|option| (node, option)));
            self.nodes.push(Node {
                parent,
                op: *op,
                options: options.clone(),
                session,
                persistent,
            });
        }
        Some(Trial { leg, route })
    }

    /// What was decided up to and including `last`.
    fn route(&self, last: Option<(usize, usize)>) -> Vec<Decision> {
        let mut route = Vec::new();
        let mut next = last;
        while let Some((node, option)) = next {
            route.push(self.nodes[node].options[option].clone());
            next = self.nodes[node].parent;
        }
        route.reverse();
        route
    }
}

/// What tells `decision`, the one at `position` of those there are, from the
/// others of its op: options that are not there now keep their numbers.
fn number(position: usize, decision: &Decision) -> usize {
    match decision {
        Decision::Choice(option) => *option,
        Decision::Call(_) | Decision::Random(_) => position,
    }
}
