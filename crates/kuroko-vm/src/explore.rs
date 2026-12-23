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
    view::{Beat, EndedView},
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
    /// To a menu, with the options that can be chosen.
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

/// Follows the story from `pc` to the next decision. Calls return their mocks.
pub(crate) struct Walker<'a> {
    pub(crate) story: &'a Story,
    pub(crate) session: Session,
    pub(crate) persistent: PersistentStore,
    pub(crate) notices: Vec<String>,
}

impl Walker<'_> {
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
            if !passed.insert(digest(story, op, &self.session, &self.persistent)) {
                let at = story.location(op);
                return if called {
                    Leg::MockLoop(at)
                } else {
                    Leg::Loop(at)
                };
            }
            called |= matches!(beat, Beat::Call(_));
            self.bind_mock(op);
            last = Some(op);
            pc = op + 1;
        }
        last.map_or(Leg::Exhausted, |op| Leg::Loop(story.location(op)))
    }

    /// Stores the mocked result of the call at `op`, if it is one.
    pub(crate) fn bind_mock(&mut self, op: usize) {
        if let Op::Beat {
            stop: StopOp::Call(call),
            ..
        } = &self.story.program.ops[op]
            && let Some(var) = &call.bind
            && let Some(value) = self.story.mock_return(&call.target)
        {
            Reducer::new(
                self.story,
                &mut self.session,
                &mut self.persistent,
                Staging::Ignore,
            )
            .assign(var, AssignOp::Set, value, op);
        }
    }
}

/// A menu waiting to be tried out.
struct Node {
    /// The menu before it and the option chosen there.
    parent: Option<(usize, usize)>,
    op: usize,
    session: Session,
    persistent: PersistentStore,
}

/// Which menu is tried next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// The nearest one, so that the first route found is the shortest.
    Nearest,
    /// For stories with more ways than can be tried: to the end first, then
    /// every option there was on the way, then on from each of those to the end,
    /// for what it decides later.
    Farthest,
}

/// Tries every option of every menu, skipping points it has already been to.
pub(crate) struct Explorer<'a> {
    story: &'a Story,
    nodes: Vec<Node>,
    queue: VecDeque<(usize, usize)>,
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

/// A tried stretch: where it led, and the options chosen until then.
pub(crate) struct Trial {
    pub(crate) leg: Leg,
    pub(crate) route: Vec<usize>,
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

    /// How many different menus were met.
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
        let (parent, session, persistent, pc) = match self.start.take() {
            Some((session, pc)) => (None, session, self.persistent.clone(), pc),
            None => {
                let (node, option) = self.queue.pop_front()?;
                let Node {
                    op,
                    session,
                    persistent,
                    ..
                } = &self.nodes[node];
                let pc = self.story.option_target(*op, option)?;
                let taken = self.taken.entry((*op, option)).or_default();
                first = *taken == 0;
                *taken += 1;
                (
                    Some((node, option)),
                    session.clone(),
                    persistent.clone(),
                    pc,
                )
            }
        };
        let route = self.route(parent);
        if self.budget == 0 {
            self.queue.clear();
            return Some(Trial {
                leg: Leg::Exhausted,
                route,
            });
        }
        let story = self.story;
        let mut walker = Walker {
            story,
            session,
            persistent,
            notices: Vec::new(),
        };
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

    /// The options chosen up to and including `last`.
    fn route(&self, last: Option<(usize, usize)>) -> Vec<usize> {
        let mut route = Vec::new();
        let mut next = last;
        while let Some((node, option)) = next {
            route.push(option);
            next = self.nodes[node].parent;
        }
        route.reverse();
        route
    }
}
