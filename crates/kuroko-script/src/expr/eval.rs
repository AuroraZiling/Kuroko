//! The deterministic evaluator of safe expressions.

use std::cmp::Ordering;

use super::{BinaryOp, Builtin, Expr, ExprError, ExprKind, UnaryOp};
use crate::{ast::AssignOp, span::Span, value::Value};

/// The value of `expr`, reading variables through `lookup`.
pub fn evaluate(expr: &Expr, lookup: &dyn Fn(&str) -> Option<Value>) -> Result<Value, ExprError> {
    let span = *expr.span;
    match &expr.kind {
        ExprKind::Literal(value) => Ok(value.clone()),
        ExprKind::List(items) => items
            .iter()
            .map(|item| evaluate(item, lookup))
            .collect::<Result<_, _>>()
            .map(Value::List),
        ExprKind::Var(path) => lookup(path)
            .ok_or_else(|| ExprError::new(span, format!("undeclared variable `{path}`"))),
        ExprKind::Unary { op, operand } => match (op, evaluate(operand, lookup)?) {
            (UnaryOp::Not, Value::Bool(b)) => Ok(Value::Bool(!b)),
            (UnaryOp::Neg, Value::Int(i)) => i
                .checked_neg()
                .map(Value::Int)
                .ok_or_else(|| overflow(span)),
            (UnaryOp::Neg, Value::Float(f)) => Ok(Value::Float(-f)),
            (_, value) => Err(wrong_type(span, &value)),
        },
        ExprKind::Binary {
            op: op @ (BinaryOp::And | BinaryOp::Or),
            left,
            right,
        } => {
            let left = boolean(left, lookup)?;
            // `&&` and `||` leave the right side alone once the left decides.
            if left == (*op == BinaryOp::Or) {
                return Ok(Value::Bool(left));
            }
            boolean(right, lookup).map(Value::Bool)
        }
        ExprKind::Binary { op, left, right } => {
            binary(*op, evaluate(left, lookup)?, evaluate(right, lookup)?, span)
        }
        ExprKind::Call { function, args } => {
            let args = args
                .iter()
                .map(|arg| evaluate(arg, lookup))
                .collect::<Result<Vec<_>, _>>()?;
            call(*function, args, span)
        }
    }
}

/// The value of `current op value`, which `@set current op= value` stores;
/// `span` is what an error points at.
pub fn assign(op: AssignOp, current: Value, value: Value, span: Span) -> Result<Value, ExprError> {
    match op {
        AssignOp::Set => Ok(value),
        AssignOp::Add => binary(BinaryOp::Add, current, value, span),
        AssignOp::Sub => binary(BinaryOp::Sub, current, value, span),
        AssignOp::Mul => binary(BinaryOp::Mul, current, value, span),
    }
}

fn boolean(expr: &Expr, lookup: &dyn Fn(&str) -> Option<Value>) -> Result<bool, ExprError> {
    match evaluate(expr, lookup)? {
        Value::Bool(b) => Ok(b),
        value => Err(ExprError::new(
            *expr.span,
            format!("expected a bool, found {}", value.value_type()),
        )),
    }
}

fn overflow(span: Span) -> ExprError {
    ExprError::new(span, "the result is out of range")
}

fn wrong_type(span: Span, value: &Value) -> ExprError {
    ExprError::new(
        span,
        format!("the operator does not apply to {}", value.value_type()),
    )
}

/// Applies a non-logical infix operator to two values.
fn binary(op: BinaryOp, left: Value, right: Value, span: Span) -> Result<Value, ExprError> {
    let not_applicable = |l: &Value, r: &Value| {
        let (symbol, l, r) = (op.symbol(), l.value_type(), r.value_type());
        ExprError::new(span, format!("`{symbol}` does not apply to {l} and {r}"))
    };
    match op {
        BinaryOp::Eq => equal(&left, &right)
            .map(Value::Bool)
            .ok_or_else(|| not_applicable(&left, &right)),
        BinaryOp::Ne => equal(&left, &right)
            .map(|equal| Value::Bool(!equal))
            .ok_or_else(|| not_applicable(&left, &right)),
        BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
            let ordering = compare(&left, &right).ok_or_else(|| not_applicable(&left, &right))?;
            Ok(Value::Bool(match op {
                BinaryOp::Lt => ordering == Ordering::Less,
                BinaryOp::Le => ordering != Ordering::Greater,
                BinaryOp::Gt => ordering == Ordering::Greater,
                _ => ordering != Ordering::Less,
            }))
        }
        _ => match (op, left, right) {
            (BinaryOp::Add, Value::String(l), Value::String(r)) => Ok(Value::String(l + &r)),
            (BinaryOp::Add, Value::List(mut l), Value::List(r)) => {
                l.extend(r);
                Ok(Value::List(l))
            }
            (BinaryOp::Add, Value::List(mut l), item) => {
                l.push(item);
                Ok(Value::List(l))
            }
            (BinaryOp::Sub, Value::List(mut l), Value::List(r)) => {
                l.retain(|item| !r.iter().any(|removed| equal(item, removed) == Some(true)));
                Ok(Value::List(l))
            }
            (BinaryOp::Sub, Value::List(mut l), item) => {
                l.retain(|kept| equal(kept, &item) != Some(true));
                Ok(Value::List(l))
            }
            (op, Value::Int(l), Value::Int(r)) => {
                let result = match op {
                    BinaryOp::Add => l.checked_add(r),
                    BinaryOp::Sub => l.checked_sub(r),
                    BinaryOp::Mul => l.checked_mul(r),
                    _ if r == 0 => return Err(ExprError::new(span, "division by zero")),
                    BinaryOp::Div => l.checked_div(r),
                    _ => l.checked_rem(r),
                };
                result.map(Value::Int).ok_or_else(|| overflow(span))
            }
            (op, l, r) => {
                let (Some(l), Some(r)) = (number(&l), number(&r)) else {
                    return Err(not_applicable(&l, &r));
                };
                if matches!(op, BinaryOp::Div | BinaryOp::Rem) && r == 0.0 {
                    return Err(ExprError::new(span, "division by zero"));
                }
                let result = match op {
                    BinaryOp::Add => l + r,
                    BinaryOp::Sub => l - r,
                    BinaryOp::Mul => l * r,
                    BinaryOp::Div => l / r,
                    _ => l % r,
                };
                result
                    .is_finite()
                    .then_some(Value::Float(result))
                    .ok_or_else(|| overflow(span))
            }
        },
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

fn compare(left: &Value, right: &Value) -> Option<Ordering> {
    match (left, right) {
        (Value::Int(l), Value::Int(r)) => Some(l.cmp(r)),
        _ => number(left)?.partial_cmp(&number(right)?),
    }
}

fn equal(left: &Value, right: &Value) -> Option<bool> {
    match (left, right) {
        (Value::Bool(_), Value::Bool(_))
        | (Value::String(_), Value::String(_))
        | (Value::List(_), Value::List(_)) => Some(left == right),
        _ => compare(left, right).map(|ordering| ordering == Ordering::Equal),
    }
}

fn call(function: Builtin, mut args: Vec<Value>, span: Span) -> Result<Value, ExprError> {
    let wrong = |value: &Value| {
        ExprError::new(
            span,
            format!("`{}` does not take {}", function.name(), value.value_type()),
        )
    };
    match function {
        Builtin::Len => match &args[0] {
            Value::List(items) => Ok(Value::Int(items.len() as i64)),
            Value::String(text) => Ok(Value::Int(text.chars().count() as i64)),
            value => Err(wrong(value)),
        },
        Builtin::Contains => match (&args[0], &args[1]) {
            (Value::List(items), value) => Ok(Value::Bool(
                items.iter().any(|item| equal(item, value) == Some(true)),
            )),
            (Value::String(text), Value::String(part)) => {
                Ok(Value::Bool(text.contains(part.as_str())))
            }
            (Value::String(_), value) | (value, _) => Err(wrong(value)),
        },
        Builtin::Min | Builtin::Max | Builtin::Clamp => {
            if let Some(value) = args.iter().find(|value| number(value).is_none()) {
                return Err(wrong(value));
            }
            // One float makes the result a float, as the static type says.
            if args.iter().any(|value| matches!(value, Value::Float(_))) {
                for value in &mut args {
                    if let Value::Int(i) = value {
                        *value = Value::Float(*i as f64);
                    }
                }
            }
            let pick = |a: Value, b: Value, keep: Ordering| {
                if compare(&b, &a) == Some(keep) { b } else { a }
            };
            let mut args = args.into_iter();
            let first = args.next().expect("the parser checked the arity");
            Ok(match function {
                Builtin::Min => args.fold(first, |a, b| pick(a, b, Ordering::Less)),
                Builtin::Max => args.fold(first, |a, b| pick(a, b, Ordering::Greater)),
                _ => {
                    let low = args.next().expect("the parser checked the arity");
                    let high = args.next().expect("the parser checked the arity");
                    pick(pick(first, low, Ordering::Greater), high, Ordering::Less)
                }
            })
        }
    }
}
