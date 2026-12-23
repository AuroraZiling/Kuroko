//! Trying out where the story can go.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
};

use kuroko_script::{Value, ast::AssignOp};

use crate::{
    compile::{Op, StopOp},
    error::{Location, VmError},
    persistent::PersistentStore,
    reduce::{Reducer, Session, Staging, Stop, lookup},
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
    for path in story.influence().at(op) {
        if let Some(value) = lookup(&session.vars, persistent, path) {
            hash(value, &mut hasher);
        }
    }
    hasher.finish()
}

fn hash(value: &Value, hasher: &mut DefaultHasher) {
    std::mem::discriminant(value).hash(hasher);
    match value {
        Value::Bool(b) => b.hash(hasher),
        Value::Int(i) => i.hash(hasher),
        Value::Float(f) => f.to_bits().hash(hasher),
        Value::String(s) => s.hash(hasher),
        Value::List(items) => {
            items.len().hash(hasher);
            items.iter().for_each(|item| hash(item, hasher));
        }
    }
}

/// Where a stretch of story without a decision led.
#[derive(Debug)]
pub(crate) enum Leg {
    /// To a menu, with the options that can be chosen; or to a call that has
    /// several results to try, by their numbers.
    Choice { op: usize, options: Vec<usize> },
    /// To the end; `op` is the last beat before it.
    Ended {
        view: EndedView,
        last: Option<usize>,
    },
    /// Into a loop no player gets out of.
    Loop(Location),
    /// Into a loop the mocked results of calls never leave.
    MockLoop(Location),
    /// To the beat it was looking for.
    Found,
    /// Beyond the budget.
    Exhausted,
}

/// Follows the story from `pc` to the next decision. Calls that decide nothing,
/// or have nothing else to return, return their mocks.
pub(crate) struct Walker<'a> {
    pub(crate) story: &'a Story,
    pub(crate) session: Session,
    pub(crate) persistent: PersistentStore,
    pub(crate) notices: Vec<String>,
    /// What the calls on the way returned, in turn, up to the last that did not
    /// return its mock. The mocks after it are in `mocks`.
    pub(crate) returned: Vec<Value>,
    mocks: Vec<Value>,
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
        }
    }

    pub(crate) fn walk(&mut self, mut pc: usize, visit: &mut dyn FnMut(usize) -> bool) -> Leg {
        let story = self.story;
        let mut passed = HashSet::new();
        let mut called = false;
        let mut last = None;
        for _ in 0..LEG_LIMIT {
            let mut reducer = Reducer::new(
                story,
                &mut self.session,
                &mut self.persistent,
                Staging::Ignore,
            );
            let stop = reducer.run(pc);
            self.notices.append(&mut reducer.notices);
            let (op, beat) = match stop {
                Err(VmError::InfiniteLoop(at)) => return Leg::Loop(at),
                Err(_) => return Leg::Exhausted,
                Ok(Stop::Ended(view)) => return Leg::Ended { view, last },
                Ok(Stop::Beat { op, beat, .. }) => (op, beat),
            };
            if visit(op) {
                return Leg::Found;
            }
            if let Beat::Choice(choice) = beat {
                let options = choice.options.iter().filter(|option| option.enabled);
                return Leg::Choice {
                    op,
                    options: options.map(|option| option.index).collect(),
                };
            }
            if matches!(beat, Beat::Call(_)) {
                let returns = story.returns_to_try(op).len();
                if returns > 0 {
                    let options = (0..returns).collect();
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
                    Reducer::new(
                        self.story,
                        &mut self.session,
                        &mut self.persistent,
                        Staging::Ignore,
                    )
                    .assign(var, AssignOp::Set, value.clone(), op);
                }
                Some(op + 1)
            }
        }
    }
}

/// A menu, or a call with several results, waiting to be tried out.
struct Node {
    /// The one before it and the option taken there.
    parent: Option<(usize, usize)>,
    op: usize,
    session: Session,
    persistent: PersistentStore,
}

/// Which menu is tried next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// The nearest one, so that the first route found is the shortest. Calls
    /// return something else than their mocks only when nothing is left to try
    /// without that, so that a route has it only if it takes that.
    Nearest,
    /// For stories with more ways than can be tried: to the end first, then
    /// every option there was on the way, then on from each of those to the end,
    /// for what it decides later.
    Farthest,
}

/// Tries every option of every menu and every result of every call, skipping
/// points it has already been to.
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
            notices: Vec::new(),
            start: Some(start),
            persistent,
        }
    }

    /// How many different menus, and calls with several results, were met.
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
                    session,
                    persistent,
                    ..
                } = &self.nodes[node];
                let taken = self.taken.entry((*op, option)).or_default();
                first = *taken == 0;
                *taken += 1;
                let mut walker = Walker::new(story, session.clone(), persistent.clone());
                let pc = walker.decide(*op, &self.decision(*op, option))?;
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
        let Walker {
            session,
            persistent,
            ..
        } = walker;
        if let Leg::Choice { op, options } = &leg
            && self.seen.insert(digest(story, *op, &session, &persistent))
        {
            let node = self.nodes.len();
            let mut options = options.clone();
            if self.order == Order::Nearest && !story.returns_to_try(*op).is_empty() {
                let others = options.split_off(1).into_iter();
                self.later.extend(others.map(|option| (node, option)));
            }
            if self.order == Order::Farthest && (new || !first) {
                let taken = |option: &usize| self.taken.get(&(*op, *option));
                options.sort_by_key(|option| taken(option).copied().unwrap_or(0));
                self.queue.push_front((node, options.remove(0)));
            }
            self.queue
                .extend(options.into_iter().map(|option| (node, option)));
            self.nodes.push(Node {
                parent,
                op: *op,
                session,
                persistent,
            });
        }
        Some(Trial { leg, route })
    }

    /// What is done to take `option` at `op`.
    fn decision(&self, op: usize, option: usize) -> Decision {
        let mut returns = self.story.returns_to_try(op);
        if returns.is_empty() {
            Decision::Choice(option)
        } else {
            Decision::Call(Some(returns.swap_remove(option)))
        }
    }

    /// What was decided up to and including `last`.
    fn route(&self, last: Option<(usize, usize)>) -> Vec<Decision> {
        let mut route = Vec::new();
        let mut next = last;
        while let Some((node, option)) = next {
            route.push(self.decision(self.nodes[node].op, option));
            next = self.nodes[node].parent;
        }
        route.reverse();
        route
    }
}
