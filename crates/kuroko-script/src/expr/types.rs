//! Static types of safe expressions.

use super::{BinaryOp, Builtin, Expr, ExprError, ExprKind, UnaryOp};
use crate::value::ValueType;

/// The type of `expr`, with the types of variables from `lookup` (which
/// returns `None` for an undeclared one).
pub fn infer_type(
    expr: &Expr,
    lookup: &dyn Fn(&str) -> Option<ValueType>,
) -> Result<ValueType, ExprError> {
    match &expr.kind {
        ExprKind::Literal(value) => Ok(value.value_type()),
        ExprKind::List(items) => {
            for item in items {
                infer_type(item, lookup)?;
            }
            Ok(ValueType::List)
        }
        ExprKind::Var(path) => lookup(path)
            .ok_or_else(|| ExprError::new(*expr.span, format!("undeclared variable `{path}`"))),
        ExprKind::Unary { op, operand } => {
            let found = infer_type(operand, lookup)?;
            match op {
                UnaryOp::Not if found == ValueType::Bool => Ok(found),
                UnaryOp::Neg if found.is_numeric() => Ok(found),
                UnaryOp::Not => Err(mismatch(operand, "`!`", "a bool", found)),
                UnaryOp::Neg => Err(mismatch(operand, "`-`", "a number", found)),
            }
        }
        ExprKind::Binary { op, left, right } => {
            let l = infer_type(left, lookup)?;
            let r = infer_type(right, lookup)?;
            op.result_type(l, r).ok_or_else(|| {
                let symbol = op.symbol();
                ExprError::new(
                    *expr.span,
                    format!("`{symbol}` does not apply to {l} and {r}"),
                )
            })
        }
        ExprKind::Call { function, args } => {
            let types = args
                .iter()
                .map(|arg| infer_type(arg, lookup))
                .collect::<Result<Vec<_>, _>>()?;
            let name = format!("`{}`", function.name());
            match function {
                Builtin::Len => match types[0] {
                    ValueType::List | ValueType::String => Ok(ValueType::Int),
                    found => Err(mismatch(&args[0], &name, "a list or a string", found)),
                },
                Builtin::Contains => match (types[0], types[1]) {
                    (ValueType::List, _) | (ValueType::String, ValueType::String) => {
                        Ok(ValueType::Bool)
                    }
                    (ValueType::String, found) => Err(mismatch(&args[1], &name, "a string", found)),
                    (found, _) => Err(mismatch(&args[0], &name, "a list", found)),
                },
                Builtin::Min | Builtin::Max | Builtin::Clamp => {
                    let mut result = ValueType::Int;
                    for (arg, found) in args.iter().zip(types) {
                        match found {
                            ValueType::Int => {}
                            ValueType::Float => result = ValueType::Float,
                            found => return Err(mismatch(arg, &name, "a number", found)),
                        }
                    }
                    Ok(result)
                }
            }
        }
    }
}

fn mismatch(at: &Expr, who: &str, expected: &str, found: ValueType) -> ExprError {
    ExprError::new(*at.span, format!("{who} expects {expected}, found {found}"))
}

impl BinaryOp {
    /// The type of applying the operator to `l` and `r`, or `None` when it
    /// does not apply to them.
    pub fn result_type(self, l: ValueType, r: ValueType) -> Option<ValueType> {
        let numeric = l.is_numeric() && r.is_numeric();
        match self {
            BinaryOp::Or | BinaryOp::And => {
                (l == ValueType::Bool && r == ValueType::Bool).then_some(ValueType::Bool)
            }
            BinaryOp::Eq | BinaryOp::Ne => (l == r || numeric).then_some(ValueType::Bool),
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                numeric.then_some(ValueType::Bool)
            }
            BinaryOp::Add if l == ValueType::String && r == ValueType::String => Some(l),
            BinaryOp::Add | BinaryOp::Sub if l == ValueType::List => Some(l),
            _ if !numeric => None,
            _ if l == ValueType::Int && r == ValueType::Int => Some(ValueType::Int),
            _ => Some(ValueType::Float),
        }
    }
}
