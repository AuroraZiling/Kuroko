//! A project's own directives: names for a few built-in ones in a row.
//!
//! They are taken apart where the script is parsed, so that everything after
//! that knows built-in directives only.

use std::{borrow::Cow, collections::BTreeMap};

use crate::{
    ast::{CustomDirective, Directive},
    diagnostic::{Problem, did_you_mean},
    directive::{is_builtin, parse_directive},
    expr::{Expr, ExprKind},
    scan::{Cursor, is_ident, is_ident_start},
    span::{Span, Trivia},
};

/// The directives a project defines, by name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shorthands {
    known: BTreeMap<String, Shorthand>,
}

/// What a project's own directive stands for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shorthand {
    /// What it is for, for those who write scripts.
    pub description: String,
    /// Its parameters, by name, with what each is where a script leaves it out.
    /// One without that has to be given.
    pub params: BTreeMap<String, Option<String>>,
    /// The built-in directives, one a line, with `{name}` for a parameter.
    pub lines: Vec<String>,
}

/// What is wrong with a definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShorthandProblem {
    /// The text that is wrong: a name, or one of the lines.
    pub at: String,
    /// What is wrong, in one sentence.
    pub message: String,
    /// How to fix it, when there is something specific to say.
    pub help: Option<String>,
}

impl Shorthands {
    /// Adds a directive.
    pub fn insert(&mut self, name: impl Into<String>, shorthand: Shorthand) {
        self.known.insert(name.into(), shorthand);
    }

    /// What `name` stands for.
    pub fn get(&self, name: &str) -> Option<&Shorthand> {
        self.known.get(name)
    }

    /// Every directive, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Shorthand)> {
        self.known
            .iter()
            .map(|(name, known)| (name.as_str(), known))
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    /// Reads the use of `name`, its arguments `rest` being at file offset `base`.
    pub(crate) fn parse(
        &self,
        name: &str,
        whole: Span,
        rest: &str,
        base: usize,
    ) -> Option<Result<Directive, Problem>> {
        let shorthand = self.get(name)?;
        let args = match arguments(rest, base) {
            Ok(args) => args,
            Err(problem) => return Some(Err(problem.help(shorthand.usage(name)))),
        };
        Some(shorthand.expand(name, whole, args))
    }
}

impl Shorthand {
    /// How the directive is written.
    pub fn usage(&self, name: &str) -> String {
        let mut usage = format!("@{name}");
        for (param, default) in &self.params {
            usage.push_str(&match default {
                Some(default) => format!(" [{param}={default}]"),
                None => format!(" {param}=<value>"),
            });
        }
        usage
    }

    /// Everything wrong with the definition of `name`.
    pub fn problems(&self, name: &str) -> Vec<ShorthandProblem> {
        let mut problems = Vec::new();
        let mut report = |at: &str, message: String, help: Option<String>| {
            let at = at.to_owned();
            problems.push(ShorthandProblem { at, message, help });
        };
        let is_name = |name: &str| name.starts_with(is_ident_start) && name.chars().all(is_ident);
        if is_builtin(name) {
            let message = format!("`@{name}` is a directive every game has");
            report(name, message, Some("choose another name".to_owned()));
        } else if !is_name(name) {
            let help = "names use letters, digits and `_`".to_owned();
            report(name, format!("`{name}` is not a valid name"), Some(help));
        }
        for param in self.params.keys().filter(|param| !is_name(param)) {
            report(param, format!("`{param}` is not a valid name"), None);
        }
        if self.lines.is_empty() {
            report(name, format!("`@{name}` does nothing"), None);
        }
        for line in &self.lines {
            let used = placeholders(line);
            let known = |param: &&str| self.params.contains_key(*param);
            if let Some(unknown) = used.iter().find(|param| !known(param)) {
                let message = format!("`@{name}` has no parameter `{unknown}`");
                let close = did_you_mean(unknown, self.params.keys().map(String::as_str));
                let help = close.map(|close| format!("did you mean `{close}`?"));
                report(line, message, help);
                continue;
            }
            let word = line.trim_start().strip_prefix('@').unwrap_or_default();
            let word = word.split(|c| !is_ident(c)).next().unwrap_or_default();
            if !is_builtin(word) {
                let message = match line.trim_start().starts_with('@') {
                    true => format!("`@{word}` is not a directive every game has"),
                    false => format!("expected a directive, found `{}`", line.trim()),
                };
                let help = "a directive of the project stands for built-in ones only".to_owned();
                report(line, message, Some(help));
                continue;
            }
            // What has to be given is not known before it is.
            let value = |param: &str| self.params.get(param).cloned().flatten();
            if used.iter().any(|param| value(param).is_none()) {
                continue;
            }
            let filled = fill(line, |param| value(param).unwrap_or_default());
            if let Err(problem) = parse_directive(filled.trim(), 0, &Shorthands::default()) {
                report(line, problem.message, problem.help);
            }
        }
        problems
    }

    /// The directives that stand for `name` with `args` at `whole`.
    fn expand(
        &self,
        name: &str,
        whole: Span,
        args: Vec<Argument<'_>>,
    ) -> Result<Directive, Problem> {
        let usage = || self.usage(name);
        for (i, arg) in args.iter().enumerate() {
            if !self.params.contains_key(arg.name) {
                let known = self.params.keys().map(String::as_str);
                let message = format!("`@{name}` has no parameter `{}`", arg.name);
                let problem = Problem::new(arg.span, message);
                return Err(match did_you_mean(arg.name, known) {
                    Some(close) => problem.help(format!("did you mean `{close}`?")),
                    None => problem.help(usage()),
                });
            }
            if args[..i].iter().any(|other| other.name == arg.name) {
                let message = format!("`{}` is given twice", arg.name);
                return Err(Problem::new(arg.span, message));
            }
        }
        let given = |param: &str| {
            let given = args.iter().find(|arg| arg.name == param);
            given.map(|arg| arg.value.to_owned())
        };
        let value = |param: &str| given(param).or_else(|| self.params.get(param).cloned()?);
        if let Some(missing) = self.params.keys().find(|param| value(param).is_none()) {
            let message = format!("`@{name}` needs `{missing}`");
            return Err(Problem::new(whole, message).help(usage()));
        }
        let mut body = Vec::new();
        for line in &self.lines {
            let filled = fill(line, |param| value(param).unwrap_or_default());
            let filled = filled.trim();
            let mut directive =
                parse_directive(filled, 0, &Shorthands::default()).map_err(|problem| {
                    let message = format!("in `@{name}`: {}", problem.message);
                    Problem::new(whole, message).help(format!("it stands for `{filled}` here"))
                })?;
            place(&mut directive, whole);
            body.push(directive);
        }
        let args = args.iter();
        let args = args.map(|arg| (arg.name.to_owned(), arg.value.to_owned()));
        Ok(Directive::Custom(CustomDirective {
            custom: name.to_owned(),
            args: args.collect(),
            body,
        }))
    }
}

/// `name=value` as it is written.
struct Argument<'a> {
    name: &'a str,
    value: &'a str,
    span: Span,
}

fn arguments(text: &str, base: usize) -> Result<Vec<Argument<'_>>, Problem> {
    let mut args = Vec::new();
    let mut cursor = Cursor::new(text, base);
    loop {
        cursor.skip_spaces();
        if cursor.at_end() {
            return Ok(args);
        }
        let start = cursor.offset();
        let name = cursor.take_while(is_ident);
        if name.is_empty() || !cursor.eat("=") {
            let rest = cursor.rest();
            cursor.advance(rest.find(char::is_whitespace).unwrap_or(rest.len()));
            let message = "a parameter is written `name=value`";
            return Err(Problem::new(cursor.span_from(start), message));
        }
        let rest = cursor.rest();
        let (mut depth, mut quoted, mut escaped) = (0_i32, false, false);
        let end = rest.find(|c: char| {
            match c {
                _ if escaped => escaped = false,
                '\\' if quoted => escaped = true,
                '"' => quoted = !quoted,
                _ if quoted => {}
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                _ => {}
            }
            c.is_whitespace() && !quoted && depth <= 0
        });
        let value = &rest[..end.unwrap_or(rest.len())];
        cursor.advance(value.len());
        let span = cursor.span_from(start);
        if value.is_empty() {
            return Err(Problem::new(span, format!("`{name}=` has no value")));
        }
        args.push(Argument { name, value, span });
    }
}

/// Goes through `line`: `visit` gets each piece of it, and whether it is the
/// name of a parameter. A variable, `{{weather}}`, is none.
fn pieces<'a>(line: &'a str, mut visit: impl FnMut(&'a str, bool)) {
    let mut rest = line;
    while let Some(at) = rest.find('{') {
        let (before, tail) = rest.split_at(at);
        visit(before, false);
        let variable = tail.starts_with("{{").then(|| tail.find("}}")).flatten();
        if let Some(end) = variable {
            visit(&tail[..end + 2], false);
            rest = &tail[end + 2..];
            continue;
        }
        let name = tail[1..].split(|c| !is_ident(c)).next().unwrap_or_default();
        let after = 1 + name.len();
        if !name.is_empty() && tail[after..].starts_with('}') {
            visit(name, true);
            rest = &tail[after + 1..];
        } else {
            visit("{", false);
            rest = &tail[1..];
        }
    }
    visit(rest, false);
}

fn placeholders(line: &str) -> Vec<&str> {
    let mut names = Vec::new();
    pieces(line, |piece, is_name| {
        if is_name {
            names.push(piece);
        }
    });
    names
}

fn fill(line: &str, value: impl Fn(&str) -> String) -> String {
    let mut filled = String::new();
    pieces(line, |piece, is_name| {
        filled.push_str(&match is_name {
            true => Cow::Owned(value(piece)),
            false => Cow::Borrowed(piece),
        });
    });
    filled
}

/// Puts everything in `directive` at `span`: it was written elsewhere.
fn place(directive: &mut Directive, span: Span) {
    match directive {
        Directive::Set {
            var_span, value, ..
        }
        | Directive::Local {
            var_span, value, ..
        } => {
            *var_span = Trivia(span);
            place_expr(value, span);
        }
        Directive::Random {
            var_span,
            low,
            high,
            ..
        } => {
            *var_span = Trivia(span);
            place_expr(low, span);
            place_expr(high, span);
        }
        Directive::Call(call) => call
            .args
            .iter_mut()
            .for_each(|(_, arg)| place_expr(arg, span)),
        Directive::CallLabel(call) => {
            call.args
                .iter_mut()
                .for_each(|(_, arg)| place_expr(arg, span));
        }
        Directive::Return { value: Some(value) } => place_expr(value, span),
        _ => {}
    }
}

fn place_expr(expr: &mut Expr, span: Span) {
    expr.span = Trivia(span);
    match &mut expr.kind {
        ExprKind::Literal(_) | ExprKind::Var(_) => {}
        ExprKind::List(items) | ExprKind::Call { args: items, .. } => {
            items.iter_mut().for_each(|item| place_expr(item, span));
        }
        ExprKind::Unary { operand, .. } => place_expr(operand, span),
        ExprKind::Binary { left, right, .. } => {
            place_expr(left, span);
            place_expr(right, span);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_are_told_from_variables() {
        let line = "@show rin/{{mood}} at={place} scale={scale";
        assert_eq!(placeholders(line), ["place"]);
        let filled = fill(line, |_| "left".to_owned());
        assert_eq!(filled, "@show rin/{{mood}} at=left scale={scale");
    }
}
