//! Directives as forms: what the cards of the visual editor show and change.
//!
//! A form's fields hold the script's own notation, such as `0.8s` or
//! `(0.5, 1)`, and a changed form is written as a line and parsed again, so
//! that the parser has the only say in what is valid.

use std::borrow::Cow;

use kuroko_script::{
    Expr, Shorthands, Trivia, Value, ValueType,
    ast::{
        Animation, AssignOp, BLENDS, BlockKind, CallDirective, Directive, EASINGS, EFFECTS,
        InlineKind, Look, ModeChange, Placement, SPRITE_ANIMATIONS, SPRITE_EFFECTS, StopTarget,
        TRANSITIONS, Tone,
    },
    expr::{ExprKind, UnaryOp},
    format_directive, format_expr, parse_scene_with, parse_text_with,
};
use serde::Serialize;

use crate::document::quote;

/// A directive's name and its values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    /// The name after the `@`.
    pub name: String,
    /// The fields, in the order they are written.
    pub fields: Vec<Field>,
}

/// One value of a directive.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Field {
    /// Its name, unique in its card.
    pub key: Cow<'static, str>,
    /// What it takes.
    #[serde(flatten)]
    pub kind: FieldKind,
    /// Its value as the script writes it; `None` when it is not written.
    pub value: Option<String>,
    /// Whether the directive is nothing without it.
    pub required: bool,
}

/// What a field takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FieldKind {
    /// The key of an asset.
    Asset {
        /// The kind of asset, as in the project's reports.
        asset: &'static str,
    },
    /// A character.
    Character,
    /// A character, or a prop as `prop:<key>`.
    Subject {
        /// Whether it can be the camera, too.
        camera: bool,
    },
    /// One of the project's animations, or `stop`.
    Keyframes,
    /// A color such as `#ffcc88`, or `none`.
    Tint,
    /// An expression of the card's character.
    Expression,
    /// An outfit of the card's character.
    Outfit,
    /// A pose of the card's character.
    Pose,
    /// Free text.
    Text,
    /// A name out of a list, or any other.
    Name,
    /// One of a few names.
    Choice {
        /// The names.
        options: Vec<&'static str>,
    },
    /// One of a few names with an optional duration.
    Animation {
        /// The names.
        options: Vec<&'static str>,
    },
    /// A time, such as `0.8s`.
    Duration,
    /// A number.
    Number {
        /// The least it is.
        min: f64,
        /// The most it is.
        max: f64,
        /// How far one step goes.
        step: f64,
    },
    /// Written or not.
    Flag,
    /// `true` or `false`.
    Bool,
    /// A slot, or a point as `(x, y)`.
    Placement,
    /// Two numbers, as `(x, y)`.
    Point,
    /// A strength with an optional duration, such as `0.7(0.5s)`.
    Shake,
    /// A variable.
    Variable,
    /// An expression.
    Expr,
    /// A label, as `#label` or `scene#label`.
    Label,
    /// The target of a call: one of the game's own screens, or a label.
    Call,
    /// A call's arguments, all of them in one text.
    Args,
    /// One argument of a call, by its name. There is one for each that is
    /// given; another is given by setting [`argument`]'s key.
    Arg {
        /// Its value, where a plain one is written.
        literal: Option<Value>,
        /// The variable, where nothing else is written.
        variable: Option<String>,
    },
    /// The name of a value that lives until the called label returns.
    Local,
    /// What a directive of the project's own is given, as it is written.
    Param {
        /// What it is when it is left out.
        usual: Option<String>,
    },
}

/// How a field is written.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Form {
    /// The value alone.
    Word,
    /// The value in quotes.
    Quoted,
    /// `key=value`
    Option,
    /// The key alone.
    Flag,
}

/// Reads the card written in `source`, `own` being the project's directives;
/// what is wrong with it otherwise.
pub fn read(source: &str, own: &Shorthands) -> Result<Card, String> {
    if let Some((name, condition)) = branch(source) {
        let condition = condition.map(|text| kuroko_script::parse_expr(text, 0));
        let condition = condition.transpose().map_err(|error| error.message)?;
        let fields = condition.map(|condition| {
            field(
                "condition",
                FieldKind::Expr,
                Some(format_expr(&condition)),
                true,
            )
        });
        return Ok(Card {
            name: name.to_owned(),
            fields: fields.into_iter().collect(),
        });
    }
    let directive = parse(source, own)?;
    let mut fields = fields(&directive, own);
    if let Directive::Call(CallDirective { args, .. }) = &directive {
        fields.extend(arguments(source, args));
    }
    Ok(Card {
        name: directive.name().to_owned(),
        fields,
    })
}

/// `source` with the field `key` set to `value`, or left out.
pub fn with(
    source: &str,
    key: &str,
    value: Option<&str>,
    own: &Shorthands,
) -> Result<String, String> {
    if let Some(name) = key.strip_prefix(ARGUMENT) {
        return with_argument(source, name, value, own);
    }
    let mut card = read(source, own)?;
    let field = card.fields.iter_mut().find(|field| field.key == key);
    let field = field.ok_or_else(|| format!("`@{}` has no `{key}`", card.name))?;
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if value.is_none() && field.required {
        return Err(format!("`@{}` needs a value here", card.name));
    }
    if card.name == "call"
        && let Some(line) = around_arguments(source, key, value)
        && parse(&line, own).is_ok()
    {
        return Ok(line);
    }
    field.value = value.map(str::to_owned);
    // Another character has other expressions and clothes, a prop that leaves
    // is placed nowhere, rain falls on everyone, and what is heard once does
    // not come in slowly.
    let leaves = card.name == "prop" && key == "clear" && value.is_some();
    for field in &mut card.fields {
        let gone = match key {
            "character" => matches!(&*field.key, "expression" | "outfit" | "pose"),
            "effect" => field.key == "on" && value.is_some_and(is_wide),
            "loop" => field.key == "fade" && value.is_none(),
            _ => leaves && !matches!(&*field.key, "key" | "clear" | "wait"),
        };
        if gone {
            field.value = None;
        }
    }
    let line = card.write();
    match branch(&line) {
        Some(_) => read(&line, own).map(|card| card.write()),
        None => parse(&line, own).map(|directive| format_directive(&directive)),
    }
}

/// What the key of an argument starts with, its name behind it.
const ARGUMENT: &str = "arg:";

/// The arguments of the call in `line`, each with its name and where all of it
/// is, and the place of the brackets. What the parser took for a call is one.
struct Written<'a> {
    /// Behind the opening bracket, and before the closing one.
    inside: Option<(usize, usize)>,
    args: Vec<(&'a str, usize, usize)>,
}

fn written(line: &str) -> Written<'_> {
    let mut args = Vec::new();
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    let (mut open, mut from) = (0, 0);
    let mut add = |from: usize, to: usize| {
        let text = &line[from..to];
        let start = from + (text.len() - text.trim_start().len());
        if let Some((name, _)) = text.split_once('=') {
            args.push((name.trim(), start, start + text.trim().len()));
        }
    };
    for (at, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' => {
                depth += 1;
                if depth == 1 {
                    (open, from) = (at + 1, at + 1);
                }
            }
            ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    add(from, at);
                    return Written {
                        inside: Some((open, at)),
                        args,
                    };
                }
            }
            ',' if depth == 1 => {
                add(from, at);
                from = at + 1;
            }
            _ => {}
        }
    }
    Written { inside: None, args }
}

/// The call in `source` with another target, or its result bound elsewhere, and
/// its arguments as they are written; `None` where it has none.
fn around_arguments(source: &str, key: &str, value: Option<&str>) -> Option<String> {
    let line = source.lines().next()?.trim_end();
    let (open, close) = written(line).inside?;
    match (key, value) {
        ("target", Some(target)) if !target.contains('#') => {
            Some(format!("@call {target}{}", &line[open - 1..]))
        }
        ("bind", Some(name)) => Some(format!("{} -> {name}", &line[..=close])),
        ("bind", None) => Some(line[..=close].to_owned()),
        _ => None,
    }
}

/// The directive of a block in `text`, as a card has it. The arguments of a call
/// are expressions of the writer's, and stay as they are written.
pub fn as_written(directive: &Directive, text: &str) -> String {
    let formatted = format_directive(directive);
    if !matches!(directive, Directive::Call(_) | Directive::CallLabel(_)) {
        return formatted;
    }
    let line = text.lines().next().unwrap_or_default();
    let Some((_, close)) = written(line).inside else {
        return formatted;
    };
    // What follows the arrow is a name. A comment behind it is no part of this.
    let bind = line[close + 1..].trim_start().strip_prefix("->");
    let end = bind.map(str::trim_start).map_or(close + 1, |bind| {
        let name = bind.find(char::is_whitespace).unwrap_or(bind.len());
        line.len() - bind.len() + name
    });
    let kept = line[..end].trim();
    match parse(kept, &Shorthands::default()) {
        Ok(read) if format_directive(&read) == formatted => kept.to_owned(),
        _ => formatted,
    }
}

/// The call in `source` with its argument `name` given as the expression
/// `value`, or left out. Every other one stays as it is written.
fn with_argument(
    source: &str,
    name: &str,
    value: Option<&str>,
    own: &Shorthands,
) -> Result<String, String> {
    if !matches!(
        parse(source, own)?,
        Directive::Call(_) | Directive::CallLabel(_)
    ) {
        return Err("only a call has arguments".to_owned());
    }
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if let Some(value) = value {
        kuroko_script::parse_expr(value, 0).map_err(|error| error.message)?;
    }
    let line = source.lines().next().unwrap_or_default().trim_end();
    let Written { inside, args } = written(line);
    let at = args.iter().position(|(known, ..)| *known == name);
    let given = value.map(|value| format!("{name}={value}"));
    let (from, to, text) = match (at, given, inside) {
        (Some(at), Some(given), _) => (args[at].1, args[at].2, given),
        // With the comma before it, or of the first the one after it.
        (Some(0), None, _) => (
            args[0].1,
            args.get(1).map_or(args[0].2, |next| next.1),
            String::new(),
        ),
        (Some(at), None, _) => (args[at - 1].2, args[at].2, String::new()),
        (None, None, _) => return Ok(line.to_owned()),
        (None, Some(given), Some((_, close))) => match args.last() {
            Some((.., end)) => (*end, *end, format!(", {given}")),
            None => (close, close, given),
        },
        (None, Some(given), None) => {
            let end = line.find("->").unwrap_or(line.len());
            let end = line[..end].trim_end().len();
            (end, end, format!("({given})"))
        }
    };
    let changed = format!("{}{text}{}", &line[..from], &line[to..]);
    parse(&changed, own)?;
    Ok(changed)
}

/// `value` as an expression writes it. Of a whole number nobody can tell in
/// JavaScript whether it was written as one: it is.
pub fn literal(value: Value) -> String {
    let value = value.clone().coerce(ValueType::Int).unwrap_or(value);
    let kind = match value {
        Value::List(items) => {
            let items = items.into_iter().map(literal).collect::<Vec<_>>();
            return format!("[{}]", items.join(", "));
        }
        value => ExprKind::Literal(value),
    };
    format_expr(&Expr {
        kind,
        span: Trivia::default(),
    })
}

/// The value of an expression that is nothing but one.
fn plain(expr: &Expr) -> Option<Value> {
    match &expr.kind {
        ExprKind::Literal(value) => Some(value.clone()),
        ExprKind::List(items) => items
            .iter()
            .map(plain)
            .collect::<Option<_>>()
            .map(Value::List),
        ExprKind::Unary {
            op: UnaryOp::Neg,
            operand,
        } => match plain(operand)? {
            Value::Int(value) => value.checked_neg().map(Value::Int),
            Value::Float(value) => Some(Value::Float(-value)),
            _ => None,
        },
        _ => None,
    }
}

/// A field for each argument of the call in `source`, with what is written.
fn arguments(source: &str, args: &[(String, Expr)]) -> Vec<Field> {
    let line = source.lines().next().unwrap_or_default();
    let written = written(line);
    let args = args.iter().map(|(name, value)| {
        let text = written.args.iter().find(|(known, ..)| known == name);
        let text = text.and_then(|(_, from, to)| line[*from..*to].split_once('='));
        Field {
            key: Cow::Owned(format!("{ARGUMENT}{name}")),
            kind: FieldKind::Arg {
                literal: plain(value),
                variable: match &value.kind {
                    ExprKind::Var(path) => Some(path.clone()),
                    _ => None,
                },
            },
            value: Some(
                text.map_or_else(|| format_expr(value), |(_, text)| text.trim().to_owned()),
            ),
            required: false,
        }
    });
    args.collect()
}

/// The directives of an option or a `{do: ...}`, each as its own source.
pub fn split_actions(source: &str, own: &Shorthands) -> Vec<String> {
    // What a line runs is no action of an option, and the other way around.
    let line = parse_text_with(&format!("{{do: {source}}}"), own).ok();
    if let Some([inline]) = line.as_deref()
        && let InlineKind::Do(actions) = &inline.kind
    {
        let actions = actions.iter();
        return actions
            .map(|action| format_directive(&action.directive))
            .collect();
    }
    let scene = format!("## x\n\n@choice\n- x -> {source}\n");
    let parsed = parse_scene_with("", &scene, own);
    let block = parsed
        .ast
        .labels
        .first()
        .and_then(|label| label.body.first());
    match block.map(|block| &block.kind) {
        Some(BlockKind::Choice(choice)) => choice.options[0]
            .actions
            .iter()
            .map(|action| format_directive(&action.directive))
            .collect(),
        _ => Vec::new(),
    }
}

/// What is wrong with an expression, if anything.
pub fn check_expr(source: &str) -> Option<String> {
    kuroko_script::parse_expr(source, 0)
        .err()
        .map(|error| error.message)
}

/// Whether `source` is a line of a condition.
pub fn is_branch(source: &str) -> bool {
    branch(source).is_some()
}

/// `if`, `elif`, `else` or `endif`, for a line of a condition.
pub fn branch_name(source: &str) -> Option<&'static str> {
    branch(source).map(|(name, _)| name)
}

/// Whether the visual editor puts the directive written in `source` in a row
/// with its neighbors: what is seen and heard, and what is noted down. What
/// leads the story somewhere has a line of its own.
pub fn in_row(source: &str) -> bool {
    let source = source.trim().trim_start_matches('@');
    let name = source.split(|c: char| !c.is_ascii_lowercase()).next();
    // What is called is a part of the story, or a screen of the game's own.
    if name == Some("call") {
        let target = source.split_whitespace().nth(1).unwrap_or_default();
        return !target.split('(').next().unwrap_or_default().contains('#');
    }
    const ALONE: [&str; 8] = [
        "choice", "if", "elif", "else", "endif", "jump", "ending", "return",
    ];
    !name.is_some_and(|name| ALONE.contains(&name))
}

/// Whether the field `key` of the directive `name` is written by its place
/// and not by its name.
pub fn is_word(name: &str, key: &str) -> bool {
    let named = matches!(
        (name, key),
        ("show", "character") | ("call", "target") | ("local" | "random", "var")
    );
    named || form(name, key) == Form::Word
}

/// `@if`, `@elif`, `@else` and `@endif`, which are no directives of their own.
fn branch(source: &str) -> Option<(&'static str, Option<&str>)> {
    let source = source.trim();
    let (name, rest) = source
        .split_once(char::is_whitespace)
        .unwrap_or((source, ""));
    match name {
        "@if" => Some(("if", Some(rest))),
        "@elif" => Some(("elif", Some(rest))),
        "@else" => Some(("else", None)),
        "@endif" => Some(("endif", None)),
        _ => None,
    }
}

fn parse(source: &str, own: &Shorthands) -> Result<Directive, String> {
    let line = source.lines().next().unwrap_or_default();
    let parsed = parse_scene_with("", &format!("## x\n\n{line}\n"), own);
    if let Some(problem) = parsed.diagnostics.into_iter().next() {
        return Err(match problem.help {
            Some(help) => format!("{}: {help}", problem.message),
            None => problem.message,
        });
    }
    let block = parsed.ast.labels.into_iter().next();
    match block.and_then(|label| label.body.into_iter().next()) {
        Some(block) => match block.kind {
            BlockKind::Directive(directive) => Ok(directive),
            _ => Err("this is no directive".to_owned()),
        },
        None => Err("this is no directive".to_owned()),
    }
}

impl Card {
    fn write(&self) -> String {
        let value = |key: &str| {
            let field = self.fields.iter().find(|field| field.key == key);
            field.and_then(|field| field.value.as_deref())
        };
        let mut line = format!("@{}", self.name);
        let mut word = |word: &str| {
            line.push(' ');
            line.push_str(word);
        };
        for field in &self.fields {
            let Some(text) = &field.value else { continue };
            match (self.name.as_str(), &*field.key) {
                _ if matches!(field.kind, FieldKind::Param { .. }) => {
                    word(&format!("{}={text}", field.key));
                }
                ("show", "character") => match value("expression") {
                    Some(expression) => word(&format!("{text}/{expression}")),
                    None => word(text),
                },
                ("show", "expression") | ("call", "args" | "bind") | ("random", "high") => {}
                // They are in `args`.
                _ if matches!(field.kind, FieldKind::Arg { .. }) => {}
                ("local" | "random", "var") => word(&format!("{text} =")),
                ("random", "low") => {
                    word(&format!("{text}..{}", value("high").unwrap_or_default()));
                }
                ("return", "value") => word(text),
                ("call", "target") => {
                    match value("args") {
                        None if text.contains('#') => word(text),
                        args => word(&format!("{text}({})", args.unwrap_or_default())),
                    }
                    if let Some(bind) = value("bind") {
                        word(&format!("-> {bind}"));
                    }
                }
                _ => match form(&self.name, &field.key) {
                    Form::Word => word(text),
                    Form::Quoted => word(&quote(text)),
                    Form::Option => word(&format!("{}={text}", field.key)),
                    Form::Flag => {
                        if text == "true" {
                            word(&field.key);
                        }
                    }
                },
            }
        }
        line
    }
}

/// Whether every game has the effect `name` and it is for the whole stage.
fn is_wide(name: &str) -> bool {
    EFFECTS.contains(&name) && !SPRITE_EFFECTS.contains(&name)
}

fn form(name: &str, key: &str) -> Form {
    match (name, key) {
        (_, "description" | "title") => Form::Quoted,
        (_, "wait" | "clear" | "reset" | "lock") | ("se", "loop") => Form::Flag,
        ("wait", "duration")
        | (_, "key" | "id" | "effect" | "target" | "mode" | "visible" | "label" | "condition")
        | ("move" | "hide", "character")
        | ("animate", _)
        | ("set" | "local" | "random", _) => Form::Word,
        _ => Form::Option,
    }
}

fn field(key: &'static str, kind: FieldKind, value: Option<String>, required: bool) -> Field {
    Field {
        key: Cow::Borrowed(key),
        kind,
        value,
        required,
    }
}

/// A time, as the script writes it.
pub(crate) fn seconds(ms: u32) -> String {
    format!("{}s", f64::from(ms) / 1000.0)
}

fn animation(animation: &Option<Animation>) -> Option<String> {
    let Animation {
        name,
        mask,
        duration_ms,
    } = animation.as_ref()?;
    let mask = mask.as_deref().map(quote);
    let arguments: Vec<_> = mask.into_iter().chain(duration_ms.map(seconds)).collect();
    Some(match arguments.is_empty() {
        true => name.clone(),
        false => format!("{name}({})", arguments.join(", ")),
    })
}

fn placement(at: &Option<Placement>) -> Option<String> {
    Some(match at.as_ref()? {
        Placement::Slot(slot) => slot.name().to_owned(),
        Placement::Point(x, y) => format!("({x}, {y})"),
    })
}

fn call_args(args: &[(String, Expr)]) -> Option<String> {
    let args: Vec<_> = args
        .iter()
        .map(|(name, value)| format!("{name}={}", format_expr(value)))
        .collect();
    (!args.is_empty()).then(|| args.join(", "))
}

fn fields(directive: &Directive, own: &Shorthands) -> Vec<Field> {
    use FieldKind as Kind;
    let asset = |asset, key: &String| field("key", Kind::Asset { asset }, Some(key.clone()), true);
    let flag = |key, set: bool| field(key, Kind::Flag, set.then(|| "true".to_owned()), false);
    let boolean =
        |key, set: &Option<bool>| field(key, Kind::Bool, set.map(|set| set.to_string()), false);
    let number = |key, value: &Option<f64>, (min, max, step)| {
        let value = value.map(|value| value.to_string());
        field(key, Kind::Number { min, max, step }, value, false)
    };
    let time = |key, ms: &Option<u32>| field(key, Kind::Duration, ms.map(seconds), false);
    let text = |key, value: &Option<String>| field(key, Kind::Text, value.clone(), false);
    let names = |options: &[&'static str]| options.to_vec();
    let animated = |key, options: &[&'static str], value: &Option<Animation>| {
        let options = options.to_vec();
        field(key, Kind::Animation { options }, animation(value), false)
    };
    let rotate = |look: &Look| number("rotate", &look.rotate, (-360.0, 360.0, 5.0));
    let opacity = |look: &Look| number("opacity", &look.opacity, (0.0, 1.0, 0.05));
    let tint = |look: &Look| field("tint", Kind::Tint, look.tint.clone(), false);
    let blend = |look: &Look| {
        let options = BLENDS.to_vec();
        field("blend", Kind::Choice { options }, look.blend.clone(), false)
    };
    let pan = |tone: &Tone| number("pan", &tone.pan, (-1.0, 1.0, 0.1));
    let lowpass = |tone: &Tone| number("lowpass", &tone.lowpass, (20.0, 20_000.0, 100.0));
    const VOLUME: (f64, f64, f64) = (0.0, 1.0, 0.05);
    const SCALE: (f64, f64, f64) = (0.1, 4.0, 0.05);
    match directive {
        Directive::Bg {
            key,
            description,
            transition,
            wait,
        } => vec![
            asset("bg", key),
            text("description", description),
            animated("transition", &TRANSITIONS, transition),
            flag("wait", *wait),
        ],
        Directive::Cg {
            key,
            description,
            transition,
            unlock,
            wait,
        } => vec![
            asset("cg", key),
            text("description", description),
            animated("transition", &TRANSITIONS, transition),
            boolean("unlock", unlock),
            flag("wait", *wait),
        ],
        Directive::Show {
            character,
            expression,
            outfit,
            pose,
            at,
            scale,
            flip,
            z,
            look,
            enter,
            wait,
        } => vec![
            field("character", Kind::Character, Some(character.clone()), true),
            field("expression", Kind::Expression, expression.clone(), false),
            field("outfit", Kind::Outfit, outfit.clone(), false),
            field("pose", Kind::Pose, pose.clone(), false),
            field("at", Kind::Placement, placement(at), false),
            number("scale", scale, SCALE),
            boolean("flip", flip),
            number("z", &z.map(f64::from), (-10.0, 10.0, 1.0)),
            rotate(look),
            opacity(look),
            tint(look),
            blend(look),
            animated("enter", &SPRITE_ANIMATIONS, enter),
            flag("wait", *wait),
        ],
        Directive::Move {
            character,
            at,
            scale,
            look,
            duration_ms,
            ease,
            wait,
        } => vec![
            field("character", Kind::Character, Some(character.clone()), true),
            field("at", Kind::Placement, placement(at), false),
            number("scale", scale, SCALE),
            rotate(look),
            opacity(look),
            tint(look),
            time("duration", duration_ms),
            field(
                "ease",
                Kind::Choice {
                    options: names(&EASINGS),
                },
                ease.clone(),
                false,
            ),
            flag("wait", *wait),
        ],
        Directive::Hide {
            character,
            exit,
            wait,
        } => vec![
            field(
                "character",
                Kind::Character,
                Some(character.clone().unwrap_or_else(|| "all".to_owned())),
                true,
            ),
            animated("exit", &SPRITE_ANIMATIONS, exit),
            flag("wait", *wait),
        ],
        Directive::Prop {
            key,
            clear: true,
            exit,
            wait,
            ..
        } => vec![
            asset("prop", &key.clone().unwrap_or_else(|| "all".to_owned())),
            flag("clear", true),
            animated("exit", &SPRITE_ANIMATIONS, exit),
            flag("wait", *wait),
        ],
        Directive::Prop {
            key,
            description,
            at,
            size,
            flip,
            z,
            look,
            enter,
            duration_ms,
            ease,
            clear,
            exit: _,
            wait,
        } => vec![
            asset("prop", &key.clone().unwrap_or_default()),
            text("description", description),
            field("at", Kind::Placement, placement(at), false),
            number("size", size, (0.05, 1.5, 0.05)),
            boolean("flip", flip),
            number("z", &z.map(f64::from), (-10.0, 10.0, 1.0)),
            rotate(look),
            opacity(look),
            tint(look),
            blend(look),
            animated("enter", &SPRITE_ANIMATIONS, enter),
            time("duration", duration_ms),
            field(
                "ease",
                Kind::Choice {
                    options: names(&EASINGS),
                },
                ease.clone(),
                false,
            ),
            flag("clear", *clear),
            flag("wait", *wait),
        ],
        Directive::Camera {
            zoom,
            pan,
            roll,
            shake,
            duration_ms,
            reset,
            wait,
        } => vec![
            number("zoom", zoom, (0.5, 4.0, 0.05)),
            field(
                "pan",
                Kind::Point,
                pan.map(|(x, y)| format!("({x}, {y})")),
                false,
            ),
            number("roll", roll, (-360.0, 360.0, 1.0)),
            field(
                "shake",
                Kind::Shake,
                shake.map(|(strength, ms)| match ms {
                    Some(ms) => format!("{strength}({})", seconds(ms)),
                    None => strength.to_string(),
                }),
                false,
            ),
            time("duration", duration_ms),
            flag("reset", *reset),
            flag("wait", *wait),
        ],
        Directive::Animate {
            on,
            animation,
            wait,
        } => vec![
            field(
                "on",
                Kind::Subject { camera: true },
                Some(on.to_string()),
                true,
            ),
            field(
                "animation",
                Kind::Keyframes,
                Some(animation.clone().unwrap_or_else(|| "stop".to_owned())),
                true,
            ),
            flag("wait", *wait),
        ],
        Directive::Fx {
            effect,
            on,
            intensity,
            duration_ms,
            clear,
        } => {
            let mut fields = vec![
                field(
                    "effect",
                    Kind::Choice {
                        options: names(&EFFECTS),
                    },
                    Some(effect.clone()),
                    true,
                ),
                number("intensity", intensity, VOLUME),
                time("duration", duration_ms),
                flag("clear", *clear),
            ];
            if !is_wide(effect) {
                let on = on.as_ref().map(ToString::to_string);
                fields.insert(1, field("on", Kind::Subject { camera: false }, on, false));
            }
            fields
        }
        Directive::Video {
            key,
            skippable,
            looped,
        } => vec![
            asset("video", key),
            boolean("skippable", skippable),
            boolean("loop", looped),
        ],
        Directive::Bgm {
            key,
            fade_ms,
            volume,
            loop_start,
            loop_end,
            next,
            tone,
        } => {
            const SECONDS: (f64, f64, f64) = (0.0, 3600.0, 0.1);
            vec![
                asset("bgm", key),
                field("next", Kind::Asset { asset: "bgm" }, next.clone(), false),
                time("fade", fade_ms),
                number("volume", volume, VOLUME),
                pan(tone),
                lowpass(tone),
                number("loop_start", loop_start, SECONDS),
                number("loop_end", loop_end, SECONDS),
            ]
        }
        Directive::Bgs {
            id,
            key,
            fade_ms,
            volume,
            tone,
        } => vec![
            field("id", Kind::Name, Some(id.clone()), true),
            asset("bgs", key),
            time("fade", fade_ms),
            number("volume", volume, VOLUME),
            pan(tone),
            lowpass(tone),
        ],
        Directive::Se {
            key,
            volume,
            rate,
            tone,
            looped,
            fade_ms,
        } => {
            let mut fields = vec![
                asset("se", key),
                number("volume", volume, VOLUME),
                number("rate", rate, (0.25, 4.0, 0.05)),
                pan(tone),
                lowpass(tone),
                flag("loop", *looped),
            ];
            if *looped {
                fields.push(time("fade", fade_ms));
            }
            fields
        }
        Directive::Voice { key, character } => vec![
            asset("voice", key),
            field("char", Kind::Character, character.clone(), false),
        ],
        Directive::Stop { target, fade_ms } => {
            let target = match target {
                StopTarget::Bgm => "bgm".to_owned(),
                StopTarget::Bgs(None) => "bgs".to_owned(),
                StopTarget::Bgs(Some(id)) => format!("bgs:{id}"),
                StopTarget::Se(None) => "se".to_owned(),
                StopTarget::Se(Some(key)) => format!("se:{key}"),
                StopTarget::Voice => "voice".to_owned(),
                StopTarget::All => "all".to_owned(),
            };
            let options = names(&["bgm", "bgs", "se", "voice", "all"]);
            vec![
                field("target", Kind::Choice { options }, Some(target), true),
                time("fade", fade_ms),
            ]
        }
        Directive::Mode { mode, own } => {
            let options = ModeChange::NAMES.iter().map(|(name, _)| *name).collect();
            let named = Some(mode.name().to_owned());
            let mut fields = vec![field("mode", Kind::Choice { options }, named, true)];
            if *mode == ModeChange::Chat {
                fields.push(field("as", Kind::Character, own.clone(), false));
            }
            fields
        }
        Directive::Hud { visible } => {
            let options = names(&["show", "hide"]);
            let value = if *visible { "show" } else { "hide" };
            let value = Some(value.to_owned());
            vec![field("visible", Kind::Choice { options }, value, true)]
        }
        Directive::Wait { duration_ms, lock } => vec![
            field(
                "duration",
                Kind::Duration,
                Some(seconds(*duration_ms)),
                true,
            ),
            flag("lock", *lock),
        ],
        Directive::Set { var, op, value, .. } => {
            let options = [AssignOp::Set, AssignOp::Add, AssignOp::Sub, AssignOp::Mul];
            let options = options.map(AssignOp::symbol).to_vec();
            vec![
                field("var", Kind::Variable, Some(var.clone()), true),
                field(
                    "op",
                    Kind::Choice { options },
                    Some(op.symbol().to_owned()),
                    true,
                ),
                field("value", Kind::Expr, Some(format_expr(value)), true),
            ]
        }
        Directive::Local { var, value, .. } => vec![
            field("var", Kind::Local, Some(var.clone()), true),
            field("value", Kind::Expr, Some(format_expr(value)), true),
        ],
        Directive::Random { var, low, high, .. } => vec![
            field("var", Kind::Variable, Some(var.clone()), true),
            field("low", Kind::Expr, Some(format_expr(low)), true),
            field("high", Kind::Expr, Some(format_expr(high)), true),
        ],
        Directive::Jump(target) => {
            vec![field("label", Kind::Label, Some(target.to_string()), true)]
        }
        Directive::Call(call) => vec![
            field("target", Kind::Call, Some(call.target.clone()), true),
            field("args", Kind::Args, call_args(&call.args), false),
            field("bind", Kind::Variable, call.bind.clone(), false),
        ],
        Directive::CallLabel(call) => vec![
            field("target", Kind::Call, Some(call.target.to_string()), true),
            field("args", Kind::Args, call_args(&call.args), false),
            field("bind", Kind::Variable, call.bind.clone(), false),
        ],
        Directive::Ending { id, title } => vec![
            field("id", Kind::Name, Some(id.clone()), true),
            text("title", title),
        ],
        Directive::Return { value } => {
            let value = value.as_ref().map(format_expr);
            vec![field("value", Kind::Expr, value, false)]
        }
        Directive::Custom(custom) => {
            let params = own.get(&custom.custom).into_iter();
            let params = params.flat_map(|known| &known.params);
            let given = |param: &str| {
                let mut args = custom.args.iter();
                args.find_map(|(name, value)| (name == param).then(|| value.clone()))
            };
            params
                .map(|(param, usual)| Field {
                    key: Cow::Owned(param.clone()),
                    kind: Kind::Param {
                        usual: usual.clone(),
                    },
                    value: given(param),
                    required: usual.is_none(),
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use kuroko_script::Shorthand;

    use super::*;

    const LINES: &[&str] = &[
        "@bg school \"A \\\"class\\\"room\" transition=dissolve(0.8s) wait",
        "@cg lake transition=none unlock=false",
        "@bg school transition=rule(\"masks/clock.png\", 1.2s)",
        "@cg lake transition=rule(\"clock\")",
        "@show rin/smile at=(0.25, 1) scale=1.1 flip=true z=2 enter=slide_left(0.4s) wait",
        "@show rin at=left",
        "@show rin/smile outfit=uniform pose=lean at=left",
        "@prop lantern \"A paper lantern\" at=(0.4, 0.7) size=0.3 flip=true z=1 enter=pop duration=0.5s ease=spring wait",
        "@prop lantern clear exit=fade(0.2s) wait",
        "@prop all clear",
        "@move rin at=center scale=1 duration=0.6s ease=spring wait",
        "@hide all exit=fade",
        "@camera zoom=1.15 pan=(-0.05, 0) roll=3 shake=0.7(0.5s) duration=0.8s",
        "@camera reset wait",
        "@fx rain intensity=0.5 duration=1s",
        "@fx rain clear",
        "@fx sakura intensity=0.7",
        "@fx glitch on=prop:lantern intensity=0.7 duration=0.5s",
        "@show rin rotate=-5 opacity=0.5 tint=#ffcc88 blend=multiply",
        "@move rin rotate=90 opacity=0 tint=none duration=1s",
        "@prop lantern at=center rotate=10 blend=add",
        "@animate rin nod wait",
        "@animate prop:lantern sway",
        "@animate camera stop",
        "@bgm intro next=evening volume=0.5 pan=-0.5 lowpass=800",
        "@bgs air wind pan=1",
        "@se crickets pan=0.5 lowpass=2000 loop fade=1s",
        "@stop se:crickets",
        "@video opening skippable=false loop=true",
        "@bgm evening fade=2s volume=0.8 loop_start=28.5714 loop_end=51.4286",
        "@bgs air wind fade=2s volume=0.35",
        "@se door volume=0.5 rate=1.2",
        "@voice v1 char=rin",
        "@stop bgs:air fade=1s",
        "@mode nvl_clear",
        "@mode chat as=rin",
        "@hud hide",
        "@wait 0.5s lock",
        "@set affection.rin += 2",
        "@jump ch02#end",
        "@jump #end",
        "@call ui:NameInput(default=\"Yuma\", maxLength=12) -> player.name",
        "@call logic:Roll()",
        "@call #greet",
        "@call ch02#greet(name=\"Rin\", times=2) -> player.name",
        "@local n = 1 + 2",
        "@random roll = 1..6",
        "@ending lamp \"The lamp\"",
        "@return",
        "@return local.n * 2",
        "@enter from=left who=rin",
        "@enter who=\"the two\"",
        "@if a > 1 && !b",
        "@elif a",
        "@else",
        "@endif",
    ];

    fn own() -> Shorthands {
        let mut own = Shorthands::default();
        let params = [("who", None), ("from", Some("right"))];
        let params = params.map(|(name, usual)| (name.to_owned(), usual.map(str::to_owned)));
        let enter = Shorthand {
            description: "Somebody comes in".to_owned(),
            params: params.into(),
            lines: vec!["@bg {from}".to_owned(), "@bgm x".to_owned()],
        };
        own.insert("enter", enter);
        own
    }

    fn with(source: &str, key: &str, value: Option<&str>) -> Result<String, String> {
        super::with(source, key, value, &own())
    }

    #[test]
    fn every_directive_is_a_form_and_back() {
        for line in LINES {
            let card = read(line, &own()).unwrap_or_else(|error| panic!("{line}: {error}"));
            assert_eq!(&card.write(), line);
        }
    }

    #[test]
    fn a_directive_of_the_project_is_a_form() {
        let card = read("@enter who=rin", &own()).expect("a card");
        let usual = Some("right".to_owned());
        assert_eq!(card.fields[0].kind, FieldKind::Param { usual });
        assert_eq!(
            with("@enter who=rin", "from", Some("left")).unwrap(),
            "@enter from=left who=rin"
        );
        assert!(with("@enter who=rin", "who", None).is_err());
        assert!(read("@enter who=rin", &Shorthands::default()).is_err());
        assert_eq!(
            split_actions("@enter who=rin; @se x", &own()),
            ["@enter who=rin", "@se x"]
        );
    }

    #[test]
    fn one_argument_changes_and_the_others_stay_as_they_are_written() {
        let call = "@call ui:Tuner( night = 1+2,label=\"a, (b\" , on=!x ) -> heard";
        let changed = |key, value| with(call, key, value).unwrap();
        assert_eq!(
            changed("arg:label", Some("\"c\"")),
            "@call ui:Tuner( night = 1+2,label=\"c\" , on=!x ) -> heard"
        );
        assert_eq!(
            changed("arg:night", None),
            "@call ui:Tuner( label=\"a, (b\" , on=!x ) -> heard"
        );
        assert_eq!(
            changed("arg:on", None),
            "@call ui:Tuner( night = 1+2,label=\"a, (b\" ) -> heard"
        );
        assert_eq!(
            changed("arg:more", Some("[1, 2]")),
            "@call ui:Tuner( night = 1+2,label=\"a, (b\" , on=!x, more=[1, 2] ) -> heard"
        );
        assert_eq!(changed("arg:none", None), call);
        assert!(with(call, "arg:night", Some("1 +")).is_err());
        assert!(with("@bg x", "arg:night", Some("1")).is_err());
        for (from, to) in [
            ("@call ui:A", "@call ui:A(n=1)"),
            ("@call ui:A -> x", "@call ui:A(n=1) -> x"),
            ("@call ui:A() -> x", "@call ui:A(n=1) -> x"),
        ] {
            let Ok(written) = with(from, "arg:n", Some("1")) else {
                // Without brackets it is no call of a screen.
                assert!(read(from, &own()).is_err(), "{from}");
                continue;
            };
            assert_eq!(written, to);
        }
        let kinds = |line: &str| {
            let card = read(line, &own()).expect("a card");
            let fields = card.fields.into_iter();
            fields
                .filter_map(|field| match field.kind {
                    FieldKind::Arg { literal, variable } => {
                        Some((field.value.unwrap_or_default(), literal, variable))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds("@call ui:A(a=-3, b=trust.sena, c=1+2, d=[\"x\"])"),
            [
                ("-3".to_owned(), Some(Value::Int(-3)), None),
                ("trust.sena".to_owned(), None, Some("trust.sena".to_owned())),
                ("1+2".to_owned(), None, None),
                (
                    "[\"x\"]".to_owned(),
                    Some(Value::List(vec![Value::String("x".to_owned())])),
                    None
                ),
            ]
        );
    }

    #[test]
    fn the_rest_of_a_call_changes_around_its_arguments() {
        let call = "@call ui:Tuner( night = 1+2 ) -> heard";
        let changed = |key, value| with(call, key, value).unwrap();
        assert_eq!(changed("bind", None), "@call ui:Tuner( night = 1+2 )");
        assert_eq!(
            changed("bind", Some("song")),
            "@call ui:Tuner( night = 1+2 ) -> song"
        );
        assert_eq!(
            changed("target", Some("ui:Radio")),
            "@call ui:Radio( night = 1+2 ) -> heard"
        );
        assert!(with(call, "target", Some("not a name")).is_err());
    }

    #[test]
    fn a_value_is_written_as_the_parser_reads_it() {
        let list = Value::List(vec![Value::Bool(true), Value::Float(0.5)]);
        for (value, text) in [
            (Value::Float(2.0), "2"),
            (Value::Float(-0.25), "-0.25"),
            (
                Value::String("say \"hi\"\n\\".to_owned()),
                r#""say \"hi\"\n\\""#,
            ),
            (list, "[true, 0.5]"),
        ] {
            assert_eq!(literal(value), text);
            assert_eq!(check_expr(text), None);
        }
    }

    #[test]
    fn a_call_leads_to_a_screen_or_a_label() {
        let call = "@call ui:Name(size=2) -> name";
        let changed = |key, value| with(call, key, value).unwrap();
        assert_eq!(
            changed("target", Some("#ask")),
            "@call #ask(size=2) -> name"
        );
        assert_eq!(with("@call #ask", "target", Some("ui:Name")).unwrap(), {
            "@call ui:Name()"
        });
        assert_eq!(
            with("@random roll = 1..6", "high", Some("20")).unwrap(),
            "@random roll = 1..20"
        );
        assert_eq!(with("@return x", "value", None).unwrap(), "@return");
    }

    #[test]
    fn what_leads_the_story_stands_alone() {
        for alone in [
            "@call #ask",
            "@call ch02#ask(who=\"#1\") -> x",
            "@return",
            "@jump #a",
        ] {
            assert!(!in_row(alone), "{alone}");
        }
        for row in [
            "@call ui:Name(text=\"#1\")",
            "@enter who=rin",
            "@random a = 1..6",
            "@se door",
        ] {
            assert!(in_row(row), "{row}");
        }
    }

    #[test]
    fn a_field_is_changed() {
        let line = "@show rin/smile at=left wait";
        let changed = |key, value| with(line, key, value);
        assert_eq!(
            changed("at", Some("(0.5, 1.0)")).unwrap(),
            "@show rin/smile at=(0.5, 1) wait"
        );
        assert_eq!(changed("wait", None).unwrap(), "@show rin/smile at=left");
        assert_eq!(
            changed("character", Some("haru")).unwrap(),
            "@show haru at=left wait"
        );
        let dressed = "@show rin/smile outfit=uniform pose=lean";
        assert_eq!(
            with(dressed, "character", Some("haru")).unwrap(),
            "@show haru"
        );
        let placed = "@prop lantern \"A lantern\" at=left size=0.4 wait";
        assert_eq!(
            with(placed, "clear", Some("true")).unwrap(),
            "@prop lantern clear wait"
        );
        assert_eq!(
            changed("scale", Some("1.20")).unwrap(),
            "@show rin/smile at=left scale=1.2 wait"
        );
        assert!(changed("scale", Some("big")).is_err());
        assert!(changed("character", None).is_err());
        assert!(changed("volume", Some("1")).is_err());
        assert_eq!(
            with("@if a", "condition", Some("a>=2")).unwrap(),
            "@if a >= 2"
        );
        assert!(with("@if a", "condition", Some("a >")).is_err());
        assert_eq!(
            with("@bg school", "description", Some("Say \"hi\"")).unwrap(),
            "@bg school \"Say \\\"hi\\\"\""
        );
    }

    #[test]
    fn actions_are_told_apart() {
        assert_eq!(
            split_actions("@set a = \"x; y\"; @jump #end", &own()),
            ["@set a = \"x; y\"", "@jump #end"]
        );
        assert!(split_actions("", &own()).is_empty());
    }
}
