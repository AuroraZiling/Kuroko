//! Which local values there are at each place of the story.
//!
//! A called label has the values it is given and those it sets itself. What is
//! there at its start depends on every way that leads to it, so that the ways
//! are followed until nothing new comes of it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use kuroko_script::{
    Expr, Span, ValueType,
    ast::{AssignOp, Block, BlockKind, Choice, Directive, Inline, JumpTarget},
    expr::{BinaryOp, infer_type},
};

use crate::{
    manifest::LOCAL_PREFIX,
    project::{Project, Scene},
};

/// The type of a value; `None` when it is not the same on every way.
type Known = Option<ValueType>;

/// The local values at a place. Where nothing leads to it, there is no telling.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Env(Option<BTreeMap<String, Known>>);

impl Env {
    /// The type of `name`, without `local.`; the outer `None` where some way
    /// here does not set it.
    pub(crate) fn get(&self, name: &str) -> Option<Known> {
        match &self.0 {
            Some(values) => values.get(name).copied(),
            None => Some(None),
        }
    }

    /// The names of the values.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().flatten().map(|(name, _)| name.as_str())
    }

    fn set(&mut self, name: &str, known: Known) {
        if let Some(values) = &mut self.0 {
            values.insert(name.to_owned(), known);
        }
    }

    /// Adds another way to the place. Whether that changes something.
    fn join(&mut self, other: &Self) -> bool {
        let Some(other) = &other.0 else {
            return false;
        };
        let Some(values) = &mut self.0 else {
            self.0 = Some(other.clone());
            return true;
        };
        let before = values.len();
        values.retain(|name, _| other.contains_key(name));
        let mut changed = values.len() != before;
        for (name, known) in values {
            let joined = either(*known, other[name]);
            changed |= *known != joined;
            *known = joined;
        }
        changed
    }
}

fn either(one: Known, other: Known) -> Known {
    match (one?, other?) {
        (one, other) if one == other => Some(one),
        (ValueType::Int, ValueType::Float) | (ValueType::Float, ValueType::Int) => {
            Some(ValueType::Float)
        }
        _ => None,
    }
}

/// What a call of a label gives.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Gives {
    /// What `@return` gives, if one gives something.
    pub(crate) value: Option<Known>,
    /// Whether some way back gives nothing.
    pub(crate) nothing: bool,
}

impl Gives {
    fn join(&mut self, other: Self) -> bool {
        let before = *self;
        self.value = match (self.value, other.value) {
            (Some(one), Some(other)) => Some(either(one, other)),
            (one, other) => one.or(other),
        };
        self.nothing |= other.nothing;
        *self != before
    }
}

/// A part of a label, on the way through it.
pub(crate) enum Step<'a> {
    Block(&'a Block),
    Condition(&'a Expr),
    /// The text of an option.
    Option(&'a [Inline]),
    /// A built-in directive: also one that a project's own stands for.
    Directive(&'a Directive, Span),
}

/// What is known of every label.
#[derive(Debug, Default)]
pub(crate) struct Locals {
    numbers: BTreeMap<(String, String), usize>,
    entries: Vec<Env>,
    gives: Vec<Gives>,
}

impl Locals {
    pub(crate) fn new(project: &Project) -> Self {
        let mut known = Self::default();
        let mut labels = Vec::new();
        for scene in project.scenes() {
            for at in 0..scene.ast.labels.len() {
                let key = (scene.id.clone(), scene.ast.labels[at].id.clone());
                // Of two labels with one id, which is an error, the first counts.
                known.numbers.entry(key).or_insert(labels.len());
                labels.push((scene, at));
            }
        }
        known.entries.resize(labels.len(), Env::default());
        known.gives.resize(labels.len(), Gives::default());
        let manifest = &project.manifest;
        let entry = (manifest.entry_scene.clone(), manifest.entry_label.clone());
        let Some(entry) = known.numbers.get(&entry).copied() else {
            return known;
        };
        known.entries[entry] = Env(Some(BTreeMap::new()));
        // The labels to look at again when what one gives changes.
        let mut users: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); labels.len()];
        let mut pending = VecDeque::from([entry]);
        let mut waiting = vec![false; labels.len()];
        waiting[entry] = true;
        while let Some(number) = pending.pop_front() {
            waiting[number] = false;
            let (scene, at) = labels[number];
            let label = &scene.ast.labels[at];
            let mut leads = Vec::new();
            let mut gives = Gives::default();
            let mut env = known.entries[number].clone();
            known.walk(project, scene, &label.body, &mut env, &mut |step, env| {
                let Step::Directive(directive, _) = step else {
                    return;
                };
                match directive {
                    Directive::Jump(to) => {
                        let to = known.number(scene, to);
                        leads.extend(to.map(|to| (to, env.clone(), true)));
                    }
                    Directive::CallLabel(call) => {
                        let args = call.args.iter();
                        let args =
                            args.map(|(name, arg)| (name.clone(), known_type(project, env, arg)));
                        let args = Env(env.0.as_ref().map(|_| args.collect()));
                        let to = known.number(scene, &call.target);
                        leads.extend(to.map(|to| (to, args, false)));
                    }
                    Directive::Return { value } if env.0.is_some() => {
                        let value = value.as_ref().map(|value| known_type(project, env, value));
                        gives.join(Gives {
                            value,
                            nothing: value.is_none(),
                        });
                    }
                    _ => {}
                }
            });
            if at + 1 < scene.ast.labels.len() {
                leads.push((number + 1, env, true));
            } else if env.0.is_some() {
                gives.nothing = true;
            }
            let mut again = |number: usize| {
                if !std::mem::replace(&mut waiting[number], true) {
                    pending.push_back(number);
                }
            };
            // Nothing goes on from where nothing leads to.
            for (to, env, goes) in leads.into_iter().filter(|(_, env, _)| env.0.is_some()) {
                users[to].insert(number);
                if goes {
                    gives.join(known.gives[to]);
                }
                if known.entries[to].join(&env) {
                    again(to);
                }
            }
            if known.gives[number].join(gives) {
                users[number].iter().for_each(|user| again(*user));
            }
        }
        known
    }

    fn number(&self, scene: &Scene, target: &JumpTarget) -> Option<usize> {
        let scene = target.scene.as_ref().unwrap_or(&scene.id);
        let key = (scene.clone(), target.label.clone());
        self.numbers.get(&key).copied()
    }

    /// What there is at the start of a label.
    pub(crate) fn entry(&self, scene: &str, label: &str) -> Env {
        let number = self.numbers.get(&(scene.to_owned(), label.to_owned()));
        number.map_or_else(Env::default, |number| self.entries[*number].clone())
    }

    /// What a call of `target` in `scene` gives.
    pub(crate) fn gives(&self, scene: &Scene, target: &JumpTarget) -> Gives {
        let number = self.number(scene, target);
        number.map_or_else(Gives::default, |number| self.gives[number])
    }

    /// Goes through `blocks` with `env`, what there is before them, and leaves in
    /// it what there is after them. `see` gets each part, and what there is there.
    pub(crate) fn walk<'b>(
        &self,
        project: &Project,
        scene: &Scene,
        blocks: &'b [Block],
        env: &mut Env,
        see: &mut dyn FnMut(Step<'b>, &Env),
    ) {
        for block in blocks {
            see(Step::Block(block), env);
            match &block.kind {
                BlockKind::Directive(directive) => {
                    self.directive(project, scene, directive, *block.span, env, see);
                }
                BlockKind::If(block) => {
                    let mut after = Env::default();
                    let mut around = true;
                    for branch in &block.branches {
                        match &branch.condition {
                            Some(condition) => see(Step::Condition(condition), env),
                            None => around = false,
                        }
                        let mut inside = env.clone();
                        self.walk(project, scene, &branch.body, &mut inside, see);
                        after.join(&inside);
                    }
                    if around {
                        after.join(env);
                    }
                    *env = after;
                }
                BlockKind::Choice(choice) => self.choice(project, scene, choice, env, see),
                BlockKind::Dialogue(_)
                | BlockKind::Narration(_)
                | BlockKind::Comment(_)
                | BlockKind::Invalid(_) => {}
            }
        }
    }

    fn choice<'b>(
        &self,
        project: &Project,
        scene: &Scene,
        choice: &'b Choice,
        env: &mut Env,
        see: &mut dyn FnMut(Step<'b>, &Env),
    ) {
        let mut after = Env::default();
        // A menu without any option to pick is skipped.
        let mut around = true;
        for option in &choice.options {
            see(Step::Option(&option.label), env);
            let disabled = option.disabled_if.as_ref();
            let conditions = option.condition.iter();
            for condition in conditions.chain(disabled.map(|disabled| &disabled.condition)) {
                see(Step::Condition(condition), env);
            }
            around &= option.condition.is_some() || disabled.is_some();
            let mut inside = env.clone();
            for action in &option.actions {
                let (directive, span) = (&action.directive, *action.span);
                self.directive(project, scene, directive, span, &mut inside, see);
            }
            after.join(&inside);
        }
        if around {
            after.join(env);
        }
        *env = after;
    }

    fn directive<'b>(
        &self,
        project: &Project,
        scene: &Scene,
        directive: &'b Directive,
        span: Span,
        env: &mut Env,
        see: &mut dyn FnMut(Step<'b>, &Env),
    ) {
        for part in directive.parts() {
            see(Step::Directive(part, span), env);
            let local = |var: &'b str| var.strip_prefix(LOCAL_PREFIX);
            match part {
                Directive::Local { var, value, .. } => {
                    let known = known_type(project, env, value);
                    env.set(var, known);
                }
                Directive::Set { var, op, value, .. } => {
                    if let Some(name) = local(var) {
                        let (before, found) =
                            (env.get(name).flatten(), known_type(project, env, value));
                        env.set(name, assigned_type(*op, before, found));
                    }
                }
                Directive::Random { var, .. } => {
                    if let Some(name) = local(var) {
                        env.set(name, Some(ValueType::Int));
                    }
                }
                Directive::Call(call) => {
                    if let Some(name) = call.bind.as_deref().and_then(local) {
                        let spec = project.extensions.calls.get(&call.target);
                        let returned = spec.and_then(|spec| spec.returns_schema.as_ref());
                        env.set(name, returned.map(|schema| schema.value_type));
                    }
                }
                Directive::CallLabel(call) => {
                    if let Some(name) = call.bind.as_deref().and_then(local) {
                        env.set(name, self.gives(scene, &call.target).value.flatten());
                    }
                }
                Directive::Jump(_) | Directive::Return { .. } | Directive::Ending { .. } => {
                    *env = Env::default();
                }
                _ => {}
            }
        }
    }
}

/// The type of what `op` leaves in a variable of type `before`.
fn assigned_type(op: AssignOp, before: Known, found: Known) -> Known {
    let op = match op {
        AssignOp::Set => return found,
        AssignOp::Add => BinaryOp::Add,
        AssignOp::Sub => BinaryOp::Sub,
        AssignOp::Mul => BinaryOp::Mul,
    };
    op.result_type(before?, found?)
}

/// The type of `expr` where `env` is what there is.
fn known_type(project: &Project, env: &Env, expr: &Expr) -> Known {
    let of = |path: &str| match path.strip_prefix(LOCAL_PREFIX) {
        Some(name) => env.get(name).flatten(),
        None => project.manifest.variable_type(path),
    };
    infer_type(expr, &of).ok()
}
