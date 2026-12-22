//! Precedence-climbing parser of safe expressions.

use super::{BinaryOp, Builtin, Expr, ExprError, ExprKind, UnaryOp};
use crate::{
    diagnostic::did_you_mean,
    scan::{Cursor, is_ident, is_ident_start},
    span::Span,
    value::Value,
};

/// How deep parentheses, prefix operators and calls may nest.
const MAX_DEPTH: usize = 48;
/// How many operands one expression may have, which bounds the depth of
/// left-nested chains and so the stack every tree walk needs.
const MAX_NODES: usize = 512;

/// Parses `text` as one expression. `base` is the byte offset of `text` in
/// its file, so spans point into the file; pass 0 for a standalone string.
pub fn parse_expr(text: &str, base: usize) -> Result<Expr, ExprError> {
    let mut parser = Parser {
        cursor: Cursor::new(text, base),
        depth: 0,
        nodes: 0,
    };
    parser.cursor.skip_spaces();
    if parser.cursor.at_end() {
        return Err(ExprError::new(
            parser.cursor.here(),
            "expected an expression",
        ));
    }
    let expr = parser.binary(0)?;
    parser.cursor.skip_spaces();
    if !parser.cursor.at_end() {
        return Err(parser.unexpected());
    }
    Ok(expr)
}

struct Parser<'a> {
    cursor: Cursor<'a>,
    depth: usize,
    nodes: usize,
}

impl Parser<'_> {
    fn unexpected(&self) -> ExprError {
        let here = self.cursor.here();
        match self.cursor.peek() {
            None => ExprError::new(here, "the expression ends too early"),
            Some('=') => ExprError::new(
                here,
                "`=` does not compare: write `==`, or assign with `@set`",
            ),
            Some('&') => ExprError::new(here, "unexpected `&`: write `&&`"),
            Some('|') => ExprError::new(here, "unexpected `|`: write `||`"),
            Some('\'') => ExprError::new(here, "strings use double quotes"),
            Some(c) => ExprError::new(here, format!("unexpected `{c}` in an expression")),
        }
    }

    fn operator(&mut self) -> Option<BinaryOp> {
        // Two-character operators first, so `<=` is not read as `<`.
        const OPERATORS: [BinaryOp; 13] = [
            BinaryOp::Or,
            BinaryOp::And,
            BinaryOp::Eq,
            BinaryOp::Ne,
            BinaryOp::Le,
            BinaryOp::Ge,
            BinaryOp::Lt,
            BinaryOp::Gt,
            BinaryOp::Add,
            BinaryOp::Sub,
            BinaryOp::Mul,
            BinaryOp::Div,
            BinaryOp::Rem,
        ];
        OPERATORS
            .into_iter()
            .find(|op| self.cursor.rest().starts_with(op.symbol()))
    }

    fn binary(&mut self, min_precedence: u8) -> Result<Expr, ExprError> {
        let mut left = self.unary()?;
        loop {
            self.cursor.skip_spaces();
            let Some(op) = self
                .operator()
                .filter(|op| op.precedence() > min_precedence)
            else {
                return Ok(left);
            };
            self.cursor.advance(op.symbol().len());
            let right = self.binary(op.precedence())?;
            let span = left.span.to(*right.span);
            left = Expr::new(
                ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            );
        }
    }

    fn unary(&mut self) -> Result<Expr, ExprError> {
        self.cursor.skip_spaces();
        self.nodes += 1;
        self.depth += 1;
        if self.depth > MAX_DEPTH || self.nodes > MAX_NODES {
            return Err(ExprError::new(
                self.cursor.here(),
                "the expression is too complex",
            ));
        }
        let start = self.cursor.offset();
        let op = match self.cursor.peek() {
            Some('!') if !self.cursor.rest().starts_with("!=") => Some(UnaryOp::Not),
            Some('-') => Some(UnaryOp::Neg),
            _ => None,
        };
        let expr = match op {
            Some(op) => {
                self.cursor.bump();
                let operand = self.unary()?;
                let span = Span::new(start, operand.span.end);
                Expr::new(
                    ExprKind::Unary {
                        op,
                        operand: Box::new(operand),
                    },
                    span,
                )
            }
            None => self.primary()?,
        };
        self.depth -= 1;
        Ok(expr)
    }

    fn primary(&mut self) -> Result<Expr, ExprError> {
        let start = self.cursor.offset();
        match self.cursor.peek() {
            Some('(') => {
                self.cursor.bump();
                let mut inner = self.binary(0)?;
                self.cursor.skip_spaces();
                if !self.cursor.eat(")") {
                    return Err(if self.cursor.at_end() {
                        ExprError::new(self.cursor.span_from(start), "missing `)`")
                    } else {
                        self.unexpected()
                    });
                }
                inner.span.0 = self.cursor.span_from(start);
                Ok(inner)
            }
            Some('[') => {
                self.cursor.bump();
                let items = self.arguments(']', start)?;
                Ok(Expr::new(
                    ExprKind::List(items),
                    self.cursor.span_from(start),
                ))
            }
            Some('"') => {
                let value = self
                    .cursor
                    .string()
                    .map_err(|(span, message)| ExprError::new(span, message))?;
                let span = self.cursor.span_from(start);
                Ok(Expr::new(ExprKind::Literal(Value::String(value)), span))
            }
            Some(c) if c.is_ascii_digit() => self.number(),
            Some(c) if is_ident_start(c) => self.name(),
            _ => Err(self.unexpected()),
        }
    }

    fn number(&mut self) -> Result<Expr, ExprError> {
        let start = self.cursor.offset();
        let mut text = self.cursor.take_while(|c| c.is_ascii_digit()).to_owned();
        let mut after_dot = self.cursor.rest().chars();
        if after_dot.next() == Some('.') && after_dot.next().is_some_and(|c| c.is_ascii_digit()) {
            self.cursor.bump();
            text.push('.');
            text.push_str(self.cursor.take_while(|c| c.is_ascii_digit()));
        }
        if self.cursor.peek().is_some_and(|c| is_ident(c) || c == '.') {
            return Err(ExprError::new(self.cursor.here(), "invalid number"));
        }
        let span = self.cursor.span_from(start);
        let value = if text.contains('.') {
            text.parse()
                .ok()
                .filter(|f: &f64| f.is_finite())
                .map(Value::Float)
        } else {
            text.parse().ok().map(Value::Int)
        };
        let value = value.ok_or_else(|| ExprError::new(span, "the number is out of range"))?;
        Ok(Expr::new(ExprKind::Literal(value), span))
    }

    fn name(&mut self) -> Result<Expr, ExprError> {
        let start = self.cursor.offset();
        let mut path = self.cursor.take_while(is_ident).to_owned();
        while self.cursor.rest().starts_with('.') {
            self.cursor.bump();
            if !self.cursor.peek().is_some_and(is_ident_start) {
                return Err(ExprError::new(
                    self.cursor.here(),
                    "expected a name after `.`",
                ));
            }
            path.push('.');
            path.push_str(self.cursor.take_while(is_ident));
        }
        let span = self.cursor.span_from(start);
        if self.cursor.peek() == Some('(') {
            let Some(function) = Builtin::ALL.into_iter().find(|b| b.name() == path) else {
                let names = Builtin::ALL.map(Builtin::name);
                let hint = did_you_mean(&path, names).map_or_else(
                    || names.join(", "),
                    |name| format!("did you mean `{name}`?"),
                );
                return Err(ExprError::new(
                    span,
                    format!("unknown function `{path}` ({hint})"),
                ));
            };
            self.cursor.bump();
            let args = self.arguments(')', start)?;
            let span = self.cursor.span_from(start);
            if !function.accepts_arity(args.len()) {
                let signature = function.signature();
                return Err(ExprError::new(span, format!("expected `{signature}`")));
            }
            return Ok(Expr::new(ExprKind::Call { function, args }, span));
        }
        let kind = match path.as_str() {
            "true" => ExprKind::Literal(Value::Bool(true)),
            "false" => ExprKind::Literal(Value::Bool(false)),
            _ => ExprKind::Var(path),
        };
        Ok(Expr::new(kind, span))
    }

    /// Comma-separated expressions up to `close`, the opening bracket (at `start`) consumed.
    fn arguments(&mut self, close: char, start: usize) -> Result<Vec<Expr>, ExprError> {
        let mut args = Vec::new();
        self.cursor.skip_spaces();
        if self.cursor.peek() == Some(close) {
            self.cursor.bump();
            return Ok(args);
        }
        loop {
            args.push(self.binary(0)?);
            self.cursor.skip_spaces();
            match self.cursor.peek() {
                Some(',') => {
                    self.cursor.bump();
                }
                Some(c) if c == close => {
                    self.cursor.bump();
                    return Ok(args);
                }
                None => {
                    let span = self.cursor.span_from(start);
                    return Err(ExprError::new(span, format!("missing `{close}`")));
                }
                Some(_) => return Err(self.unexpected()),
            }
        }
    }
}
