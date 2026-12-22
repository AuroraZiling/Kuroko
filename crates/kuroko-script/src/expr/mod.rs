//! The safe expression subset: no loops, no recursion, no side effects.
//!
//! Integer arithmetic is exact and checked: `/` and `%` on two ints truncate
//! towards zero, and overflow or division by zero is an [`ExprError`], never
//! a panic. Mixing an int with a float gives a float. `+` joins strings and
//! lists and appends a value to a list; `-` removes a value from a list.

mod eval;
mod parse;
mod types;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use self::{
    eval::{assign, evaluate},
    parse::parse_expr,
    types::infer_type,
};
use crate::{
    span::{Span, Trivia},
    value::Value,
};

/// An expression with the span it was written at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    /// What the expression computes.
    pub kind: ExprKind,
    /// Where it was written.
    pub span: Trivia<Span>,
}

/// The kinds of expressions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExprKind {
    /// A bool, int, float or string literal.
    Literal(Value),
    /// A list literal, `[a, b]`.
    List(Vec<Expr>),
    /// A variable path such as `affection.rin` or `persistent.cleared`.
    Var(String),
    /// A prefix operator.
    Unary {
        /// The operator.
        op: UnaryOp,
        /// What it applies to.
        operand: Box<Expr>,
    },
    /// An infix operator.
    Binary {
        /// The operator.
        op: BinaryOp,
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// A call of a pure built-in.
    Call {
        /// The built-in.
        function: Builtin,
        /// Its arguments.
        args: Vec<Expr>,
    },
}

/// Prefix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaryOp {
    /// `!`
    Not,
    /// `-`
    Neg,
}

/// Infix operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl BinaryOp {
    /// The operator as written.
    pub fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Or => "||",
            BinaryOp::And => "&&",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
        }
    }

    /// Binding strength; a higher one binds tighter. All operators are left associative.
    pub fn precedence(self) -> u8 {
        match self {
            BinaryOp::Or => 1,
            BinaryOp::And => 2,
            BinaryOp::Eq | BinaryOp::Ne => 3,
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => 4,
            BinaryOp::Add | BinaryOp::Sub => 5,
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem => 6,
        }
    }
}

/// The pure built-in functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Builtin {
    /// `contains(list, value)`; also `contains(text, part)`.
    Contains,
    /// `len(list)` or `len(text)`, in characters.
    Len,
    /// `min(a, b, ...)`.
    Min,
    /// `max(a, b, ...)`.
    Max,
    /// `clamp(value, low, high)`.
    Clamp,
}

impl Builtin {
    /// Every built-in.
    pub const ALL: [Builtin; 5] = [
        Builtin::Contains,
        Builtin::Len,
        Builtin::Min,
        Builtin::Max,
        Builtin::Clamp,
    ];

    /// The name it is called by.
    pub fn name(self) -> &'static str {
        match self {
            Builtin::Contains => "contains",
            Builtin::Len => "len",
            Builtin::Min => "min",
            Builtin::Max => "max",
            Builtin::Clamp => "clamp",
        }
    }

    fn accepts_arity(self, count: usize) -> bool {
        match self {
            Builtin::Contains => count == 2,
            Builtin::Len => count == 1,
            Builtin::Min | Builtin::Max => count >= 2,
            Builtin::Clamp => count == 3,
        }
    }

    fn signature(self) -> &'static str {
        match self {
            Builtin::Contains => "contains(list, value)",
            Builtin::Len => "len(value)",
            Builtin::Min => "min(a, b, ...)",
            Builtin::Max => "max(a, b, ...)",
            Builtin::Clamp => "clamp(value, low, high)",
        }
    }
}

/// Why an expression could not be parsed, typed or evaluated.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("{message}")]
pub struct ExprError {
    /// The offending part.
    pub span: Span,
    /// What is wrong.
    pub message: String,
}

impl ExprError {
    pub(crate) fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
        }
    }
}

impl Expr {
    pub(crate) fn new(kind: ExprKind, span: Span) -> Self {
        Self {
            kind,
            span: Trivia(span),
        }
    }

    /// Calls `visit` with the path and span of every variable the expression reads.
    pub fn visit_vars(&self, visit: &mut impl FnMut(&str, Span)) {
        match &self.kind {
            ExprKind::Literal(_) => {}
            ExprKind::Var(path) => visit(path, *self.span),
            ExprKind::Unary { operand, .. } => operand.visit_vars(visit),
            ExprKind::Binary { left, right, .. } => {
                left.visit_vars(visit);
                right.visit_vars(visit);
            }
            ExprKind::List(items) | ExprKind::Call { args: items, .. } => {
                for item in items {
                    item.visit_vars(visit);
                }
            }
        }
    }
}
