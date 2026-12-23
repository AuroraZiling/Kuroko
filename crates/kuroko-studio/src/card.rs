//! Directives as forms: what the cards of the visual editor show and change.
//!
//! A form's fields hold the script's own notation, such as `0.8s` or
//! `(0.5, 1)`, and a changed form is written as a line and parsed again, so
//! that the parser has the only say in what is valid.

use kuroko_script::{
    Expr,
    ast::{
        Animation, AssignOp, BlockKind, Directive, EASINGS, EFFECTS, ModeChange, Placement,
        SPRITE_ANIMATIONS, StopTarget, TRANSITIONS,
    },
    format_directive, format_expr, parse_scene,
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
    pub key: &'static str,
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
    /// The target of a call.
    Call,
    /// A call's arguments.
    Args,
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

/// Reads the card written in `source`; what is wrong with it otherwise.
pub fn read(source: &str) -> Result<Card, String> {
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
    let directive = parse(source)?;
    Ok(Card {
        name: directive.name().to_owned(),
        fields: fields(&directive),
    })
}

/// `source` with the field `key` set to `value`, or left out.
pub fn with(source: &str, key: &str, value: Option<&str>) -> Result<String, String> {
    let mut card = read(source)?;
    let field = card.fields.iter_mut().find(|field| field.key == key);
    let field = field.ok_or_else(|| format!("`@{}` has no `{key}`", card.name))?;
    let value = value.map(str::trim).filter(|value| !value.is_empty());
    if value.is_none() && field.required {
        return Err(format!("`@{}` needs a value here", card.name));
    }
    field.value = value.map(str::to_owned);
    // Another character has other expressions and clothes, and a prop that
    // leaves is placed nowhere.
    let leaves = card.name == "prop" && key == "clear" && value.is_some();
    for field in &mut card.fields {
        let gone = match key {
            "character" => matches!(field.key, "expression" | "outfit" | "pose"),
            _ => leaves && !matches!(field.key, "key" | "clear" | "wait"),
        };
        if gone {
            field.value = None;
        }
    }
    let line = card.write();
    match branch(&line) {
        Some(_) => read(&line).map(|card| card.write()),
        None => parse(&line).map(|directive| format_directive(&directive)),
    }
}

/// The directives of an option or a `{do: ...}`, each as its own source.
pub fn split_actions(source: &str) -> Vec<String> {
    let scene = format!("## x\n\n@choice\n- x -> {source}\n");
    let parsed = parse_scene("", &scene);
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
    const ALONE: [&str; 8] = [
        "choice", "if", "elif", "else", "endif", "jump", "ending", "return",
    ];
    !name.is_some_and(|name| ALONE.contains(&name))
}

/// Whether the field `key` of the directive `name` is written by its place
/// and not by its name.
pub fn is_word(name: &str, key: &str) -> bool {
    let named = matches!((name, key), ("show", "character") | ("call", "target"));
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

fn parse(source: &str) -> Result<Directive, String> {
    let line = source.lines().next().unwrap_or_default();
    let parsed = parse_scene("", &format!("## x\n\n{line}\n"));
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
            match (self.name.as_str(), field.key) {
                ("show", "character") => match value("expression") {
                    Some(expression) => word(&format!("{text}/{expression}")),
                    None => word(text),
                },
                ("show", "expression") | ("call", "args" | "bind") => {}
                ("call", "target") => {
                    word(&format!("{text}({})", value("args").unwrap_or_default()));
                    if let Some(bind) = value("bind") {
                        word(&format!("-> {bind}"));
                    }
                }
                _ => match form(&self.name, field.key) {
                    Form::Word => word(text),
                    Form::Quoted => word(&quote(text)),
                    Form::Option => word(&format!("{}={text}", field.key)),
                    Form::Flag => {
                        if text == "true" {
                            word(field.key);
                        }
                    }
                },
            }
        }
        line
    }
}

fn form(name: &str, key: &str) -> Form {
    match (name, key) {
        (_, "description" | "title") => Form::Quoted,
        (_, "wait" | "clear" | "reset" | "lock") => Form::Flag,
        ("wait", "duration")
        | (_, "key" | "id" | "effect" | "target" | "mode" | "visible" | "label" | "condition")
        | ("move" | "hide", "character")
        | ("set", _) => Form::Word,
        _ => Form::Option,
    }
}

fn field(key: &'static str, kind: FieldKind, value: Option<String>, required: bool) -> Field {
    Field {
        key,
        kind,
        value,
        required,
    }
}

fn seconds(ms: u32) -> String {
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

fn fields(directive: &Directive) -> Vec<Field> {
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
            animated("enter", &SPRITE_ANIMATIONS, enter),
            flag("wait", *wait),
        ],
        Directive::Move {
            character,
            at,
            scale,
            duration_ms,
            ease,
            wait,
        } => vec![
            field("character", Kind::Character, Some(character.clone()), true),
            field("at", Kind::Placement, placement(at), false),
            number("scale", scale, SCALE),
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
        Directive::Fx {
            effect,
            intensity,
            duration_ms,
            clear,
        } => vec![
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
        ],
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
        } => {
            const SECONDS: (f64, f64, f64) = (0.0, 3600.0, 0.1);
            vec![
                asset("bgm", key),
                time("fade", fade_ms),
                number("volume", volume, VOLUME),
                number("loop_start", loop_start, SECONDS),
                number("loop_end", loop_end, SECONDS),
            ]
        }
        Directive::Bgs {
            id,
            key,
            fade_ms,
            volume,
        } => vec![
            field("id", Kind::Name, Some(id.clone()), true),
            asset("bgs", key),
            time("fade", fade_ms),
            number("volume", volume, VOLUME),
        ],
        Directive::Se { key, volume, rate } => vec![
            asset("se", key),
            number("volume", volume, VOLUME),
            number("rate", rate, (0.25, 4.0, 0.05)),
        ],
        Directive::Voice { key, character } => vec![
            asset("voice", key),
            field("char", Kind::Character, character.clone(), false),
        ],
        Directive::Stop { target, fade_ms } => {
            let target = match target {
                StopTarget::Bgm => "bgm".to_owned(),
                StopTarget::Bgs(None) => "bgs".to_owned(),
                StopTarget::Bgs(Some(id)) => format!("bgs:{id}"),
                StopTarget::Voice => "voice".to_owned(),
                StopTarget::All => "all".to_owned(),
            };
            let options = names(&["bgm", "bgs", "voice", "all"]);
            vec![
                field("target", Kind::Choice { options }, Some(target), true),
                time("fade", fade_ms),
            ]
        }
        Directive::Mode { mode } => {
            let mode = match mode {
                ModeChange::Adv => "adv",
                ModeChange::Nvl => "nvl",
                ModeChange::NvlClear => "nvl_clear",
            };
            let options = names(&["adv", "nvl", "nvl_clear"]);
            vec![field(
                "mode",
                Kind::Choice { options },
                Some(mode.to_owned()),
                true,
            )]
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
        Directive::Jump(target) => {
            let scene = target.scene.as_deref().unwrap_or_default();
            let label = format!("{scene}#{}", target.label);
            vec![field("label", Kind::Label, Some(label), true)]
        }
        Directive::Call(call) => vec![
            field("target", Kind::Call, Some(call.target.clone()), true),
            field("args", Kind::Args, call_args(&call.args), false),
            field("bind", Kind::Variable, call.bind.clone(), false),
        ],
        Directive::Ending { id, title } => vec![
            field("id", Kind::Name, Some(id.clone()), true),
            text("title", title),
        ],
        Directive::Return => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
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
        "@camera zoom=1.15 pan=(-0.05, 0) shake=0.7(0.5s) duration=0.8s",
        "@camera reset wait",
        "@fx rain intensity=0.5 duration=1s",
        "@fx rain clear",
        "@fx sakura intensity=0.7",
        "@video opening skippable=false loop=true",
        "@bgm evening fade=2s volume=0.8 loop_start=28.5714 loop_end=51.4286",
        "@bgs air wind fade=2s volume=0.35",
        "@se door volume=0.5 rate=1.2",
        "@voice v1 char=rin",
        "@stop bgs:air fade=1s",
        "@mode nvl_clear",
        "@hud hide",
        "@wait 0.5s lock",
        "@set affection.rin += 2",
        "@jump ch02#end",
        "@jump #end",
        "@call ui:NameInput(default=\"Yuma\", maxLength=12) -> player.name",
        "@call logic:Roll()",
        "@ending lamp \"The lamp\"",
        "@return",
        "@if a > 1 && !b",
        "@elif a",
        "@else",
        "@endif",
    ];

    #[test]
    fn every_directive_is_a_form_and_back() {
        for line in LINES {
            let card = read(line).unwrap_or_else(|error| panic!("{line}: {error}"));
            assert_eq!(&card.write(), line);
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
            split_actions("@set a = \"x; y\"; @jump #end"),
            ["@set a = \"x; y\"", "@jump #end"]
        );
        assert!(split_actions("").is_empty());
    }
}
