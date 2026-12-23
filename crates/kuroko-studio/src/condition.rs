//! Conditions as a list of comparisons, which is how most of them are written:
//! `affection.rin >= 2 && !read_letter`.
//!
//! Studio shows such a condition in plain words and changes it part by part.
//! Anything more is left as the text it is.

use kuroko_script::{
    Value,
    expr::{BinaryOp, Expr, ExprKind, UnaryOp},
    format_expr, parse_expr,
};
use serde::{Deserialize, Serialize};

/// A condition of comparisons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    /// One that holds is enough; otherwise all have to.
    pub any: bool,
    /// The comparisons, at least one.
    pub tests: Vec<Test>,
}

/// A variable compared with a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Test {
    /// The variable's path.
    pub variable: String,
    /// `==`, `!=`, `<`, `<=`, `>` or `>=`.
    pub op: String,
    /// A literal or another variable, as the script writes it.
    pub value: String,
}

const OPS: [BinaryOp; 6] = [
    BinaryOp::Eq,
    BinaryOp::Ne,
    BinaryOp::Lt,
    BinaryOp::Le,
    BinaryOp::Gt,
    BinaryOp::Ge,
];

/// Reads `source`; `None` when it is more than a list of comparisons, or no
/// expression.
pub fn read(source: &str) -> Option<Condition> {
    let expr = parse_expr(source, 0).ok()?;
    let any = matches!(
        expr.kind,
        ExprKind::Binary {
            op: BinaryOp::Or,
            ..
        }
    );
    let join = if any { BinaryOp::Or } else { BinaryOp::And };
    let mut tests = Vec::new();
    flatten(&expr, join, &mut tests)?;
    Some(Condition { any, tests })
}

fn flatten(expr: &Expr, join: BinaryOp, tests: &mut Vec<Test>) -> Option<()> {
    match &expr.kind {
        ExprKind::Binary { op, left, right } if *op == join => {
            flatten(left, join, tests)?;
            flatten(right, join, tests)
        }
        _ => {
            tests.push(test(expr)?);
            Some(())
        }
    }
}

fn test(expr: &Expr) -> Option<Test> {
    let holds = |variable: &str, holds: bool| Test {
        variable: variable.to_owned(),
        op: BinaryOp::Eq.symbol().to_owned(),
        value: holds.to_string(),
    };
    match &expr.kind {
        ExprKind::Var(path) => Some(holds(path, true)),
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => match &operand.kind {
            ExprKind::Var(path) => Some(holds(path, false)),
            _ => None,
        },
        ExprKind::Binary { op, left, right } if OPS.contains(op) && is_plain(right) => {
            let ExprKind::Var(path) = &left.kind else {
                return None;
            };
            Some(Test {
                variable: path.clone(),
                op: op.symbol().to_owned(),
                value: format_expr(right),
            })
        }
        _ => None,
    }
}

/// Whether a value is a literal or a variable.
fn is_plain(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Var(_) => true,
        ExprKind::Literal(value) => !matches!(value, Value::List(_)),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => matches!(operand.kind, ExprKind::Literal(_)),
        _ => false,
    }
}

impl Condition {
    /// The condition as the script writes it; what is wrong with it otherwise.
    pub fn write(&self) -> Result<String, String> {
        let tests: Result<Vec<_>, _> = self.tests.iter().map(Test::write).collect();
        let join = if self.any { " || " } else { " && " };
        let source = tests?.join(join);
        let expr = parse_expr(&source, 0).map_err(|error| error.message)?;
        Ok(format_expr(&expr))
    }
}

impl Test {
    fn write(&self) -> Result<String, String> {
        let Self {
            variable,
            op,
            value,
        } = self;
        let source = match (op.as_str(), value.trim()) {
            ("==", "true") | ("!=", "false") => variable.clone(),
            ("==", "false") | ("!=", "true") => format!("!{variable}"),
            (op, value) => format!("{variable} {op} {value}"),
        };
        // Each has to stand alone, so that none reaches into the next.
        let expr = parse_expr(&source, 0).map_err(|error| error.message)?;
        test(&expr)
            .map(|_| source)
            .ok_or_else(|| format!("`{value}` is no single value"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(source: &str, any: bool, expected: &[(&str, &str, &str)]) {
        let test = |&(variable, op, value): &(&str, &str, &str)| Test {
            variable: variable.to_owned(),
            op: op.to_owned(),
            value: value.to_owned(),
        };
        let tests = expected.iter().map(test).collect();
        assert_eq!(read(source), Some(Condition { any, tests }), "{source}");
    }

    #[test]
    fn comparisons_are_told_apart() {
        is("read_letter", false, &[("read_letter", "==", "true")]);
        is("!read_letter", false, &[("read_letter", "==", "false")]);
        is(
            "affection.rin >= 2 && !read_letter && name != \"Yuma\"",
            false,
            &[
                ("affection.rin", ">=", "2"),
                ("read_letter", "==", "false"),
                ("name", "!=", "\"Yuma\""),
            ],
        );
        is(
            "a > -1 || a < b",
            true,
            &[("a", ">", "-1"), ("a", "<", "b")],
        );
    }

    #[test]
    fn what_is_more_stays_text() {
        for source in [
            "a > 1 && (b || c)",
            "a + 1 > 2",
            "2 < a",
            "a > b + 1",
            "!(a > 1)",
            "a >",
            "",
        ] {
            assert_eq!(read(source), None, "{source}");
        }
    }

    #[test]
    fn a_condition_is_written_as_it_was() {
        for source in ["a", "!a", "a >= 2 && !b", "a == \"x || y\" || b != 1.5"] {
            assert_eq!(read(source).unwrap().write().as_deref(), Ok(source));
        }
    }

    #[test]
    fn a_value_does_not_reach_further() {
        let test = |variable: &str, value: &str| Condition {
            any: false,
            tests: vec![Test {
                variable: variable.to_owned(),
                op: "==".to_owned(),
                value: value.to_owned(),
            }],
        };
        assert!(test("a", "1 || true").write().is_err());
        assert!(test("a", "").write().is_err());
        assert!(test("a b", "1").write().is_err());
        assert_eq!(test("a", "2").write().as_deref(), Ok("a == 2"));
    }
}
