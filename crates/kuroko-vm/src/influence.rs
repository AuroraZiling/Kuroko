//! Which variables still matter at a point of the story.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_project::{LOCAL_PREFIX, Manifest};
use kuroko_script::{
    Expr, ValueType,
    ast::{AssignOp, DisabledIf},
    expr::{BinaryOp, ExprKind, infer_type},
};

use crate::compile::{Op, Program, StopOp};

/// For every op, the variables that can decide where the story goes from
/// there. Two states that differ in others only go on alike, so trying things
/// out needs just one of them: twenty flags that are asked for once each are
/// then twenty small questions, not a million playthroughs.
///
/// The local values are those of the label the op is in. What matters of the
/// ones of a label that waits for a call to be over is what matters behind the
/// call.
#[derive(Debug)]
pub(crate) struct Influence {
    vars: Vec<String>,
    /// One bit for each variable, in `words` words for each op.
    bits: Vec<u64>,
    words: usize,
}

/// What an op does with variables.
#[derive(Debug, Default)]
struct Reads {
    /// Those that decide something here.
    here: Vec<usize>,
    /// Those that only make the new value of another one: they matter when it
    /// does.
    into: Vec<(usize, Vec<usize>)>,
    /// The one that has a new value for certain: what it was no longer matters.
    sets: Option<usize>,
}

/// A row of bits, one for each variable.
struct Row(Vec<u64>);

impl Row {
    fn add(&mut self, other: &[u64]) {
        let pairs = self.0.iter_mut().zip(other);
        pairs.for_each(|(row, other)| *row |= other);
    }

    fn add_masked(&mut self, other: &[u64], mask: impl Fn(usize) -> u64) {
        let pairs = self.0.iter_mut().zip(other).enumerate();
        pairs.for_each(|(word, (row, other))| *row |= other & mask(word));
    }

    fn add_all(&mut self, vars: &[usize]) {
        vars.iter().for_each(|var| self.0[var / 64] |= bit(*var));
    }
}

fn bit(var: usize) -> u64 {
    1 << (var % 64)
}

impl Influence {
    pub(crate) fn new(program: &Program, manifest: &Manifest) -> Self {
        let mut vars = Vars::default();
        let reads = program.ops.iter().map(|op| vars.read_by(op, manifest));
        let reads: Vec<Reads> = reads.collect();
        let back = calls_by_return(program);
        let words = vars.names.len().div_ceil(64);
        let mut local = Row(vec![0; words]);
        for (name, var) in &vars.numbers {
            if name.starts_with(LOCAL_PREFIX) {
                local.add_all(&[*var]);
            }
        }
        let (locals, others) = (|word: usize| local.0[word], |word: usize| !local.0[word]);
        let binds: Vec<Option<usize>> = program
            .ops
            .iter()
            .map(|op| match op {
                Op::Enter { bind, .. } => vars.numbers.get(bind.as_ref()?).copied(),
                _ => None,
            })
            .collect();
        let mut bits = vec![0; reads.len() * words];
        let mut row = Row(vec![0; words]);
        // What matters after an op matters before it, unless it is a jump back
        // that has not been looked at: those take another round.
        let mut changed = words > 0;
        while changed {
            changed = false;
            for (op, reads) in reads.iter().enumerate().rev() {
                row.0.fill(0);
                let at = |op: usize| &bits[op * words..][..words];
                let has = |row: &[u64], var: usize| row[var / 64] & bit(var) != 0;
                match &program.ops[op] {
                    Op::Enter { target, .. } => {
                        // The label has nothing local but what it is given.
                        let inside = at(*target);
                        row.add_masked(inside, others);
                        for (var, from) in &reads.into {
                            if has(inside, *var) {
                                row.add_all(from);
                            }
                        }
                        row.add_masked(at(op + 1), locals);
                    }
                    Op::Return { .. } => {
                        for call in back.get(&op).into_iter().flatten() {
                            let after = at(call + 1);
                            row.add_masked(after, others);
                            if binds[*call].is_some_and(|var| has(after, var)) {
                                reads.into.iter().for_each(|(_, from)| row.add_all(from));
                            }
                        }
                    }
                    _ => {
                        program.successors(op, &mut |next| row.add(at(next)));
                        let matters = |(var, _): &&(usize, _)| has(&row.0, *var);
                        let into: Vec<_> = reads.into.iter().filter(matters).collect();
                        if let Some(var) = reads.sets {
                            row.0[var / 64] &= !bit(var);
                        }
                        into.iter().for_each(|(_, from)| row.add_all(from));
                    }
                }
                row.add_all(&reads.here);
                let before = &mut bits[op * words..][..words];
                if before != row.0 {
                    before.copy_from_slice(&row.0);
                    changed = true;
                }
            }
        }
        Self {
            vars: vars.names,
            bits,
            words,
        }
    }

    /// Whether `var` matters from `op` on.
    pub(crate) fn has(&self, op: usize, var: &str) -> bool {
        self.at(op).any(|name| name == var)
    }

    /// The variables that matter from `op` on, as scripts write them.
    pub(crate) fn at(&self, op: usize) -> impl Iterator<Item = &str> {
        let row = &self.bits[op * self.words..][..self.words];
        let set = |(word, bits): (usize, &u64)| {
            let bits = *bits;
            let set = (0..64).filter(move |bit| bits & (1 << bit) != 0);
            set.map(move |bit| word * 64 + bit)
        };
        row.iter()
            .enumerate()
            .flat_map(set)
            .map(|var| self.vars[var].as_str())
    }
}

/// The calls that each `@return` can be the end of.
fn calls_by_return(program: &Program) -> BTreeMap<usize, Vec<usize>> {
    let mut calls: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (op, call) in program.ops.iter().enumerate() {
        if let Op::Enter { target, .. } = call {
            calls.entry(*target).or_default().push(op);
        }
    }
    let mut back: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (target, calls) in calls {
        let mut passed = BTreeSet::from([target]);
        let mut pending = vec![target];
        while let Some(op) = pending.pop() {
            if let Op::Return { .. } = program.ops[op] {
                back.entry(op).or_default().extend(&calls);
            }
            program.successors(op, &mut |next| {
                if passed.insert(next) {
                    pending.push(next);
                }
            });
        }
    }
    back
}

/// The variables met so far, by number.
#[derive(Default)]
struct Vars {
    names: Vec<String>,
    numbers: BTreeMap<String, usize>,
}

impl Vars {
    fn number(&mut self, name: &str) -> usize {
        if let Some(number) = self.numbers.get(name) {
            return *number;
        }
        let number = self.names.len();
        self.names.push(name.to_owned());
        self.numbers.insert(name.to_owned(), number);
        number
    }

    fn of<'e>(&mut self, exprs: impl IntoIterator<Item = &'e Expr>) -> Vec<usize> {
        let mut vars = Vec::new();
        for expr in exprs {
            expr.visit_vars(&mut |name, _| vars.push(self.number(name)));
        }
        vars
    }

    fn read_by(&mut self, op: &Op, manifest: &Manifest) -> Reads {
        let here = |here| Reads {
            here,
            ..Reads::default()
        };
        match op {
            Op::Branch { condition, .. } => here(self.of([condition])),
            // Whether it fails is worth a notice, whatever becomes of the value.
            Op::Set { value, .. } if can_fail(value) => here(self.of([value])),
            Op::Set {
                var,
                op,
                value,
                once,
            } => {
                let number = self.number(var);
                let certain = *op == AssignOp::Set && once.is_none() && fits(var, value, manifest);
                Reads {
                    here: Vec::new(),
                    into: vec![(number, self.of([value]))],
                    sets: certain.then_some(number),
                }
            }
            Op::Random { var, low, high } => {
                let number = self.number(var);
                let ends = [low, high].map(|end| match end.kind {
                    ExprKind::Literal(kuroko_script::Value::Int(end)) => Some(end),
                    _ => None,
                });
                let certain = matches!(ends, [Some(low), Some(high)] if low <= high);
                Reads {
                    // Whether there is a result at all.
                    here: self.of([low, high]),
                    into: Vec::new(),
                    sets: certain.then_some(number),
                }
            }
            Op::Enter { args, .. } => Reads {
                here: self.of(args.iter().map(|(_, arg)| arg).filter(|arg| can_fail(arg))),
                into: args
                    .iter()
                    .map(|(name, arg)| {
                        let var = self.number(&format!("{LOCAL_PREFIX}{name}"));
                        (var, self.of([arg]))
                    })
                    .collect(),
                sets: None,
            },
            Op::Return { value: Some(value) } if can_fail(value) => here(self.of([value])),
            Op::Return { value: Some(value) } => Reads {
                into: vec![(0, self.of([value]))],
                ..Reads::default()
            },
            Op::Beat {
                stop: StopOp::Choice { options, .. },
                ..
            } => {
                let conditions = options.iter().flat_map(|option| {
                    let disabled = option.disabled_if.as_ref();
                    let disabled = disabled.map(|DisabledIf { condition, .. }| condition);
                    option.condition.iter().chain(disabled)
                });
                here(self.of(conditions))
            }
            Op::Beat {
                stop: StopOp::Call(call),
                ..
            } => here(
                self.of(call
                    .args
                    .iter()
                    .map(|(_, arg)| arg)
                    .filter(|arg| can_fail(arg))),
            ),
            _ => Reads::default(),
        }
    }
}

/// Whether `var` can hold what `value` gives, as far as types tell.
fn fits(var: &str, value: &Expr, manifest: &Manifest) -> bool {
    if var.starts_with(LOCAL_PREFIX) {
        return true;
    }
    let found = infer_type(value, &|path| manifest.variable_type(path));
    let declared: Option<ValueType> = manifest.variable_type(var);
    matches!((declared, found), (Some(declared), Ok(found)) if declared.accepts(found))
}

/// Whether evaluating `expr` can fail for some values of its variables. Their
/// types are declared, which leaves a division by zero, and numbers too large for
/// any story.
fn can_fail(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Literal(_) | ExprKind::Var(_) => false,
        ExprKind::Unary { operand, .. } => can_fail(operand),
        ExprKind::Binary { op, left, right } => {
            matches!(op, BinaryOp::Div | BinaryOp::Rem) || can_fail(left) || can_fail(right)
        }
        ExprKind::List(items) | ExprKind::Call { args: items, .. } => items.iter().any(can_fail),
    }
}
