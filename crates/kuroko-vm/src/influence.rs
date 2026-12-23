//! Which variables still matter at a point of the story.

use std::collections::BTreeMap;

use kuroko_script::{
    Expr,
    ast::DisabledIf,
    expr::{BinaryOp, ExprKind},
};

use crate::compile::{Op, Program, StopOp};

/// For every op, the variables that can decide where the story goes from
/// there. Two states that differ in others only go on alike, so trying things
/// out needs just one of them: twenty flags that are asked for once each are
/// then twenty small questions, not a million playthroughs.
#[derive(Debug)]
pub(crate) struct Influence {
    vars: Vec<String>,
    /// One bit for each variable, in `words` words for each op.
    bits: Vec<u64>,
    words: usize,
}

/// The variables an op reads.
#[derive(Debug, Default)]
struct Reads {
    /// Those that decide something here.
    here: Vec<usize>,
    /// Those that only make the new value of a variable: they matter when it
    /// does.
    into: Option<(usize, Vec<usize>)>,
}

impl Influence {
    pub(crate) fn new(program: &Program) -> Self {
        let mut vars = Vars::default();
        let reads: Vec<Reads> = program.ops.iter().map(|op| vars.read_by(op)).collect();
        let words = vars.names.len().div_ceil(64);
        let mut bits = vec![0; reads.len() * words];
        let mut row = vec![0; words];
        // What matters after an op matters before it, unless it is a jump back
        // that has not been looked at: those take another round.
        let mut changed = words > 0;
        while changed {
            changed = false;
            for (op, reads) in reads.iter().enumerate().rev() {
                row.fill(0);
                program.successors(op, &mut |next| {
                    let after = &bits[next * words..][..words];
                    row.iter_mut()
                        .zip(after)
                        .for_each(|(row, after)| *row |= after);
                });
                if let Some((var, from)) = &reads.into
                    && row[var / 64] & (1 << (var % 64)) != 0
                {
                    from.iter().for_each(|var| row[var / 64] |= 1 << (var % 64));
                }
                (reads.here.iter()).for_each(|var| row[var / 64] |= 1 << (var % 64));
                let before = &mut bits[op * words..][..words];
                if before != row {
                    before.copy_from_slice(&row);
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

    fn read_by(&mut self, op: &Op) -> Reads {
        let here = |here| Reads { here, into: None };
        match op {
            Op::Branch { condition, .. } => here(self.of([condition])),
            // Whether it fails is worth a notice, whatever becomes of the value.
            Op::Set { value, .. } if can_fail(value) => here(self.of([value])),
            Op::Set { var, value, .. } => Reads {
                here: Vec::new(),
                into: Some((self.number(var), self.of([value]))),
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
