//! Parsing one `@` directive.

use crate::{
    ast::{
        Action, Animation, AssignOp, BLENDS, CallDirective, ChoiceLimit, Directive, EASINGS,
        EFFECTS, JumpTarget, LabelCall, Look, ModeChange, NO_TINT, Placement, RULE,
        SPRITE_ANIMATIONS, SPRITE_EFFECTS, Slot, StopTarget, Subject, Tone,
    },
    diagnostic::{Problem, did_you_mean},
    expr::{Expr, ExprError, parse_expr},
    name::fill_name,
    scan::{Cursor, is_id, is_ident, is_ident_start, is_key, is_var_path},
    shorthand::Shorthands,
    span::{Span, Trivia},
};

type Result<T> = std::result::Result<T, Problem>;

/// The usage line of every directive, shown as help for a malformed one.
/// `@if`, `@elif`, `@else`, `@endif` and `@choice` are read by the block
/// parser but listed here for suggestions.
const USAGE: [(&str, &str); 30] = [
    (
        "bg",
        r#"@bg <key> ["description"] [transition=<name>(<dur>)|rule("<mask>", <dur>)] [wait]"#,
    ),
    (
        "cg",
        r#"@cg <key> ["description"] [transition=<name>(<dur>)|rule("<mask>", <dur>)] [unlock=true|false] [wait]"#,
    ),
    (
        "show",
        "@show <char>[/<expr>] [outfit=<name>] [pose=<name>] [at=<slot|(x,y)>] [scale=<f>] [flip=true|false] [z=<int>] [rotate=<deg>] [opacity=<f>] [tint=<#rrggbb|none>] [blend=normal|add|multiply|screen] [enter=<anim>(<dur>)] [wait]",
    ),
    (
        "move",
        "@move <char> [at=<slot|(x,y)>] [scale=<f>] [rotate=<deg>] [opacity=<f>] [tint=<#rrggbb|none>] [duration=<dur>] [ease=<curve>] [wait]",
    ),
    ("hide", "@hide <char|all> [exit=<anim>(<dur>)] [wait]"),
    (
        "prop",
        r#"@prop <key> ["description"] [at=<slot|(x,y)>] [size=<f>] [flip=true|false] [z=<int>] [rotate=<deg>] [opacity=<f>] [tint=<#rrggbb|none>] [blend=normal|add|multiply|screen] [enter=<anim>(<dur>)] [duration=<dur>] [ease=<curve>] [wait] or @prop <key|all> clear [exit=<anim>(<dur>)] [wait]"#,
    ),
    (
        "animate",
        "@animate <char|prop:<key>|camera> <name|stop> [wait]",
    ),
    (
        "camera",
        "@camera [zoom=<f>] [pan=(x,y)] [roll=<deg>] [shake=<intensity>(<dur>)] [duration=<dur>] [reset] [wait]",
    ),
    (
        "fx",
        "@fx <name> [on=<char|prop:<key>>] [intensity=<f>] [duration=<dur>] [clear]",
    ),
    (
        "video",
        "@video <key> [skippable=true|false] [loop=true|false]",
    ),
    (
        "bgm",
        "@bgm <key> [next=<key>] [fade=<dur>] [volume=<f>] [pan=<f>] [lowpass=<hz>] [loop_start=<sec>] [loop_end=<sec>]",
    ),
    (
        "bgs",
        "@bgs <id> <key> [fade=<dur>] [volume=<f>] [pan=<f>] [lowpass=<hz>]",
    ),
    (
        "se",
        "@se <key> [volume=<f>] [rate=<f>] [pan=<f>] [lowpass=<hz>] [loop] [fade=<dur>]",
    ),
    ("voice", "@voice <key> [char=<id>]"),
    (
        "stop",
        "@stop bgm|bgs[:<id>]|se[:<key>]|voice|all [fade=<dur>]",
    ),
    ("mode", "@mode adv|nvl|nvl_clear|bubble|chat [as=<char>]"),
    ("hud", "@hud show|hide"),
    ("wait", "@wait <dur> [lock]"),
    ("set", "@set <var> =|+=|-=|*= <expr>"),
    ("local", "@local <name> = <expr>"),
    ("random", "@random <var> = <low>..<high>"),
    ("jump", "@jump #<label> or @jump <scene_id>#<label>"),
    (
        "call",
        "@call [<scene_id>]#<label>|ui:Name|logic:Name [(k=v, ...)] [-> <var>]",
    ),
    ("ending", r#"@ending <ending_id> ["Ending Title"]"#),
    ("return", "@return [<expr>]"),
    ("if", "@if <expr>"),
    ("elif", "@elif <expr>"),
    ("else", "@else"),
    ("endif", "@endif"),
    (
        "choice",
        "@choice [timeout=<dur> default=<n>], then `- <label> [if: <expr>] -> <actions>` lines",
    ),
];

/// Whether every game has the directive `name`.
pub(crate) fn is_builtin(name: &str) -> bool {
    usage(name).is_some()
}

/// How each built-in directive is written, by name.
pub fn directive_usage() -> impl Iterator<Item = (&'static str, &'static str)> {
    USAGE.into_iter()
}

fn usage(name: &str) -> Option<&'static str> {
    USAGE
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, usage)| *usage)
}

/// Splits `@name rest` into the name (with its span) and the arguments
/// (with their file offset).
pub(crate) fn split_name(text: &str, base: usize) -> (&str, Span, &str, usize) {
    let mut cursor = Cursor::new(text, base);
    cursor.eat("@");
    let name = cursor.take_while(is_ident);
    let span = cursor.span_from(base);
    (name, span, cursor.rest(), cursor.offset())
}

/// Parses `text`, a directive starting with `@` at file offset `base`.
pub(crate) fn parse_directive(
    text: &str,
    base: usize,
    shorthands: &Shorthands,
) -> Result<Directive> {
    let (name, name_span, rest, rest_base) = split_name(text, base);
    let Some(usage) = usage(name) else {
        let whole = Span::new(base, base + text.trim_end().len());
        if let Some(custom) = shorthands.parse(name, whole, rest, rest_base) {
            return custom;
        }
        let problem = Problem::new(name_span, format!("unknown directive `@{name}`"));
        let own = shorthands.iter().map(|(name, _)| name);
        return Err(
            match did_you_mean(name, USAGE.iter().map(|(name, _)| *name).chain(own)) {
                Some(known) => problem.help(format!("did you mean `@{known}`?")),
                None => problem.help("escape a literal `@` at the start of a line as `\\@`"),
            },
        );
    };
    if rest.chars().next().is_some_and(|c| !c.is_whitespace()) {
        let here = Cursor::new(rest, rest_base).here();
        return Err(Problem::new(here, format!("expected a space after `@{name}`")).help(usage));
    }
    parse_named(name, name_span, rest, rest_base).map_err(|problem| {
        if problem.help.is_some() {
            problem
        } else {
            problem.help(usage)
        }
    })
}

/// Parses `;`-separated directives, the content of a choice's actions or a
/// `{do: ...}` cue.
pub(crate) fn parse_actions(
    text: &str,
    base: usize,
    shorthands: &Shorthands,
) -> Result<Vec<Action>> {
    let mut actions = Vec::new();
    for (start, part) in split_top_level(text, ';') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let at = base + start + (part.len() - part.trim_start().len());
        let span = Span::new(at, at + trimmed.len());
        if !trimmed.starts_with('@') {
            return Err(
                Problem::new(span, format!("expected a directive, found `{trimmed}`"))
                    .help("separate directives with `;`, each starting with `@`"),
            );
        }
        actions.push(Action {
            directive: parse_directive(trimmed, at, shorthands)?,
            span: Trivia(span),
        });
    }
    Ok(actions)
}

/// Splits `text` at every `separator` outside strings, parentheses and brackets.
fn split_top_level(text: &str, separator: char) -> Vec<(usize, &str)> {
    let mut parts = Vec::new();
    let mut start = 0;
    let (mut depth, mut quoted, mut escaped) = (0_i32, false, false);
    for (i, c) in text.char_indices() {
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if c == separator && depth <= 0 => {
                parts.push((start, &text[start..i]));
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push((start, &text[start..]));
    parts
}

fn parse_named(name: &str, name_span: Span, rest: &str, base: usize) -> Result<Directive> {
    match name {
        "set" => return parse_set(rest, base),
        "local" => return parse_local(rest, base),
        "random" => return parse_random(rest, base),
        "return" => {
            let value = (!rest.trim().is_empty()).then(|| expression(rest, base));
            let value = value.transpose()?;
            return Ok(Directive::Return { value });
        }
        "call" => return parse_call(rest, base),
        "jump" => return parse_jump(rest, base),
        "if" | "elif" | "else" | "endif" | "choice" => {
            return Err(Problem::new(
                name_span,
                format!("`@{name}` must be on a line of its own"),
            ));
        }
        _ => {}
    }
    let mut args = Args::scan(name_span, rest, base)?;
    let directive = match name {
        "bg" => Directive::Bg {
            key: args.key("a background key")?,
            description: args.string(),
            transition: args.transition()?,
            wait: args.flag("wait"),
        },
        "cg" => Directive::Cg {
            key: args.key("a CG key")?,
            description: args.string(),
            transition: args.transition()?,
            unlock: args.bool("unlock")?,
            wait: args.flag("wait"),
        },
        "show" => {
            let word = args.word("a character")?;
            let (character, expression) = match word.text.split_once('/') {
                Some((character, expression)) => (character, Some(expression)),
                None => (word.text, None),
            };
            check_id(character, word.span, "character")?;
            if let Some(expression) = expression {
                check_open_id(expression, word.span, "expression")?;
            }
            Directive::Show {
                character: character.to_owned(),
                expression: expression.map(str::to_owned),
                outfit: args.open_id("outfit")?,
                pose: args.open_id("pose")?,
                at: args.placement()?,
                scale: args.number("scale", 0.01, 10.0)?,
                flip: args.bool("flip")?,
                z: args.integer("z")?,
                look: args.look(true)?,
                enter: args.animation("enter", &SPRITE_ANIMATIONS)?,
                wait: args.flag("wait"),
            }
        }
        "move" => Directive::Move {
            character: args.id("a character")?,
            at: args.placement()?,
            scale: args.number("scale", 0.01, 10.0)?,
            look: args.look(false)?,
            duration_ms: args.duration("duration")?,
            ease: args.one_of("ease", &EASINGS)?,
            wait: args.flag("wait"),
        },
        "hide" => {
            let character = args.id("a character, or `all`")?;
            Directive::Hide {
                character: (character != "all").then_some(character),
                exit: args.animation("exit", &SPRITE_ANIMATIONS)?,
                wait: args.flag("wait"),
            }
        }
        "prop" => parse_prop(name_span, &mut args)?,
        "animate" => {
            let wait = args.flag("wait");
            let word = args.word("a character, `prop:<key>` or `camera`")?;
            let on = subject(word)?;
            let name = args.id("an animation, or `stop`")?;
            Directive::Animate {
                on,
                animation: (name != "stop").then_some(name),
                wait,
            }
        }
        "camera" => {
            let camera = Directive::Camera {
                zoom: args.number("zoom", 0.1, 10.0)?,
                pan: args.point("pan")?,
                roll: args.number("roll", -360.0, 360.0)?,
                shake: args.shake()?,
                duration_ms: args.duration("duration")?,
                reset: args.flag("reset"),
                wait: args.flag("wait"),
            };
            if matches!(
                camera,
                Directive::Camera {
                    zoom: None,
                    pan: None,
                    roll: None,
                    shake: None,
                    reset: false,
                    ..
                }
            ) && args.is_empty()
            {
                return Err(Problem::new(name_span, "`@camera` changes nothing"));
            }
            camera
        }
        "fx" => {
            let word = args.word("an effect")?;
            check_id(word.text, word.span, "effect")?;
            let on = args.take_named("on");
            let on = on.map(|on| subject(on).map(|found| (found, on.span)));
            let on = on.transpose()?;
            if let Some((on, span)) = &on {
                if *on == Subject::Camera {
                    let problem = Problem::new(*span, "an effect on the camera is on the stage");
                    return Err(problem.help("leave `on=` out"));
                }
                if EFFECTS.contains(&word.text) && !SPRITE_EFFECTS.contains(&word.text) {
                    let message = format!("`{}` is for the whole stage", word.text);
                    let known = SPRITE_EFFECTS.join("`, `");
                    let problem = Problem::new(*span, message);
                    let help = format!("on one character or prop there are `{known}`");
                    return Err(problem.help(help));
                }
            }
            Directive::Fx {
                effect: word.text.to_owned(),
                intensity: args.number("intensity", 0.0, 1.0)?,
                duration_ms: args.duration("duration")?,
                clear: args.flag("clear"),
                on: on.map(|(on, _)| on),
            }
        }
        "video" => Directive::Video {
            key: args.key("a video key")?,
            skippable: args.bool("skippable")?,
            looped: args.bool("loop")?,
        },
        "bgm" => {
            let key = args.key("a music key")?;
            let next = args.named_key("next")?;
            let fade_ms = args.duration("fade")?;
            let volume = args.number("volume", 0.0, 1.0)?;
            let tone = args.tone()?;
            let loop_start = args.number("loop_start", 0.0, f64::MAX)?;
            let end_span = args.span_of("loop_end");
            let loop_end = args.number("loop_end", 0.0, f64::MAX)?;
            if let (Some(end), Some(span)) = (loop_end, end_span)
                && end <= loop_start.unwrap_or(0.0)
            {
                return Err(Problem::new(
                    span,
                    "`loop_end` must come after `loop_start`",
                ));
            }
            Directive::Bgm {
                key,
                next,
                fade_ms,
                volume,
                tone,
                loop_start,
                loop_end,
            }
        }
        "bgs" => Directive::Bgs {
            id: args.id("an ambience id")?,
            key: args.key("an ambience key")?,
            fade_ms: args.duration("fade")?,
            volume: args.number("volume", 0.0, 1.0)?,
            tone: args.tone()?,
        },
        "se" => {
            let looped = args.flag("loop");
            Directive::Se {
                key: args.key("a sound key")?,
                volume: args.number("volume", 0.0, 1.0)?,
                rate: args.number("rate", 0.1, 8.0)?,
                tone: args.tone()?,
                looped,
                fade_ms: match looped {
                    true => args.duration("fade")?,
                    false => None,
                },
            }
        }
        "voice" => {
            let key = args.key("a voice key")?;
            Directive::Voice {
                key,
                character: args.named_id("char")?,
            }
        }
        "stop" => {
            let word = args.word("`bgm`, `bgs`, `se`, `voice` or `all`")?;
            let target = match word.text.split_once(':') {
                None => match word.text {
                    "bgm" => Some(StopTarget::Bgm),
                    "bgs" => Some(StopTarget::Bgs(None)),
                    "se" => Some(StopTarget::Se(None)),
                    "voice" => Some(StopTarget::Voice),
                    "all" => Some(StopTarget::All),
                    _ => None,
                },
                Some(("bgs", id)) if !id.is_empty() && id.chars().all(is_id) => {
                    Some(StopTarget::Bgs(Some(id.to_owned())))
                }
                Some(("se", key)) if check_key(key, word.span).is_ok() => {
                    Some(StopTarget::Se(Some(key.to_owned())))
                }
                Some(_) => None,
            };
            let target = target.ok_or_else(|| {
                Problem::new(word.span, format!("`@stop` does not know `{}`", word.text))
            })?;
            Directive::Stop {
                target,
                fade_ms: args.duration("fade")?,
            }
        }
        "mode" => {
            let word = args.word("`adv`, `nvl`, `nvl_clear`, `bubble` or `chat`")?;
            let known = ModeChange::NAMES.iter();
            let Some((_, mode)) = known.clone().find(|(name, _)| *name == word.text) else {
                let problem = Problem::new(word.span, format!("unknown mode `{}`", word.text));
                return Err(
                    match did_you_mean(word.text, known.map(|(name, _)| *name)) {
                        Some(name) => problem.help(format!("did you mean `{name}`?")),
                        None => problem,
                    },
                );
            };
            let own = args.named_id("as")?;
            if own.is_some() && *mode != ModeChange::Chat {
                let message = "only `@mode chat` has `as=`: it says whose phone it is";
                return Err(Problem::new(word.span, message));
            }
            Directive::Mode { mode: *mode, own }
        }
        "hud" => {
            let word = args.word("`show` or `hide`")?;
            let visible = match word.text {
                "show" => true,
                "hide" => false,
                other => {
                    return Err(Problem::new(
                        word.span,
                        format!("expected `show` or `hide`, found `{other}`"),
                    ));
                }
            };
            Directive::Hud { visible }
        }
        "wait" => {
            let word = args.word("a duration")?;
            Directive::Wait {
                duration_ms: parse_duration(word.text, word.span)?,
                lock: args.flag("lock"),
            }
        }
        "ending" => Directive::Ending {
            id: args.id("an ending id")?,
            title: args.string(),
        },
        _ => unreachable!("`USAGE` lists only directives handled here"),
    };
    args.finish()?;
    Ok(directive)
}

/// A prop is placed, or leaves: neither takes the options of the other.
fn parse_prop(name: Span, args: &mut Args<'_>) -> Result<Directive> {
    let clear = args.flag("clear");
    let key = args.key("a prop's key")?;
    let key = (key != "all").then_some(key);
    let wait = args.flag("wait");
    if clear {
        return Ok(Directive::Prop {
            key,
            description: None,
            at: None,
            size: None,
            flip: None,
            z: None,
            look: Look::default(),
            enter: None,
            duration_ms: None,
            ease: None,
            clear,
            exit: args.animation("exit", &SPRITE_ANIMATIONS)?,
            wait,
        });
    }
    if key.is_none() {
        let problem = Problem::new(name, "all props together can only be cleared");
        return Err(problem.help("write `@prop all clear`"));
    }
    Ok(Directive::Prop {
        key,
        description: args.string(),
        at: args.placement()?,
        size: args.number("size", 0.01, 3.0)?,
        flip: args.bool("flip")?,
        z: args.integer("z")?,
        look: args.look(true)?,
        enter: args.animation("enter", &SPRITE_ANIMATIONS)?,
        duration_ms: args.duration("duration")?,
        ease: args.one_of("ease", &EASINGS)?,
        clear,
        exit: None,
        wait,
    })
}

/// Reads what an animation or an effect is on.
fn subject(word: Word<'_>) -> Result<Subject> {
    let subject = Subject::from(word.text.to_owned());
    match &subject {
        Subject::Character(id) => check_id(id, word.span, "character")?,
        Subject::Prop(key) => check_key(key, word.span)?,
        Subject::Camera => {}
    }
    Ok(subject)
}

/// Whether `text` is a color as `@show tint=` takes it.
fn is_color(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or_default();
    digits.len() == 6 && digits.bytes().all(|c| c.is_ascii_hexdigit())
}

fn expr_problem(error: ExprError) -> Problem {
    Problem::new(error.span, error.message)
}

/// Parses an expression, reporting its error as a [`Problem`].
pub(crate) fn expression(text: &str, base: usize) -> Result<Expr> {
    parse_expr(text, base).map_err(expr_problem)
}

/// Reads the variable at the start of an assignment.
fn assigned(cursor: &mut Cursor<'_>) -> Result<(String, Span)> {
    cursor.skip_spaces();
    let start = cursor.offset();
    let var = cursor.take_while(|c| is_ident(c) || c == '.').to_owned();
    let var_span = cursor.span_from(start);
    if !is_var_path(&var) {
        let span = if var.is_empty() {
            cursor.here()
        } else {
            var_span
        };
        return Err(Problem::new(
            span,
            "expected a variable, such as `affection.rin`",
        ));
    }
    cursor.skip_spaces();
    Ok((var, var_span))
}

fn parse_local(rest: &str, base: usize) -> Result<Directive> {
    let mut cursor = Cursor::new(rest, base);
    cursor.skip_spaces();
    let start = cursor.offset();
    let var = cursor.take_while(|c| is_ident(c) || c == '.').to_owned();
    let var_span = cursor.span_from(start);
    let own = var.strip_prefix("local.");
    if own.is_some() || !var.starts_with(is_ident_start) || !var.chars().all(is_ident) {
        let span = match var.is_empty() {
            true => cursor.here(),
            false => var_span,
        };
        let name = own.filter(|own| !own.is_empty()).unwrap_or("count");
        let problem = Problem::new(span, "expected a name of one part");
        return Err(problem.help(format!(
            "write `@local {name} = 1`; it is read as `local.{name}`"
        )));
    }
    cursor.skip_spaces();
    if !cursor.eat("=") || cursor.peek() == Some('=') {
        return Err(Problem::new(cursor.here(), "expected a single `=`"));
    }
    Ok(Directive::Local {
        var,
        var_span: Trivia(var_span),
        value: expression(cursor.rest(), cursor.offset())?,
    })
}

fn parse_random(rest: &str, base: usize) -> Result<Directive> {
    let mut cursor = Cursor::new(rest, base);
    let (var, var_span) = assigned(&mut cursor)?;
    if !cursor.eat("=") {
        return Err(Problem::new(cursor.here(), "expected `=`"));
    }
    let (range, at) = (cursor.rest(), cursor.offset());
    let Some(dots) = range_dots(range) else {
        let span = Span::new(at, at + range.trim_end().len());
        let problem = Problem::new(span, "expected a range of whole numbers");
        return Err(problem.help("write both ends: `1..6`"));
    };
    Ok(Directive::Random {
        var,
        var_span: Trivia(var_span),
        low: expression(&range[..dots], at)?,
        high: expression(&range[dots + 2..], at + dots + 2)?,
    })
}

/// The offset of the `..` between the ends of a range.
fn range_dots(text: &str) -> Option<usize> {
    let (mut quoted, mut escaped) = (false, false);
    text.char_indices().find_map(|(i, c)| {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '.' if !quoted && text[i..].starts_with("..") => return Some(i),
            _ => {}
        }
        None
    })
}

/// Reads what a `@choice` line says about the time there is.
pub(crate) fn parse_limit(at: Span, rest: &str, base: usize) -> Result<Option<ChoiceLimit>> {
    let mut args = Args::scan(at, rest, base)?;
    let default_span = args.span_of("default");
    let (timeout_ms, default) = (args.duration("timeout")?, args.integer("default")?);
    args.finish()?;
    match (timeout_ms, default) {
        (None, None) => Ok(None),
        (Some(0), _) => Err(Problem::new(at, "`timeout` is longer than nothing")),
        (Some(timeout_ms), Some(default)) if default >= 1 => Ok(Some(ChoiceLimit {
            timeout_ms,
            default: default as usize - 1,
        })),
        (Some(_), Some(_)) => Err(Problem::new(
            default_span.unwrap_or(at),
            "options are counted from 1",
        )),
        (Some(_), None) => Err(Problem::new(at, "a `timeout` needs a `default`")
            .help("say which option is taken then: `@choice timeout=5s default=2`")),
        (None, Some(_)) => Err(Problem::new(at, "a `default` needs a `timeout`")
            .help("say how long the player has: `@choice timeout=5s default=2`")),
    }
}

fn parse_set(rest: &str, base: usize) -> Result<Directive> {
    let mut cursor = Cursor::new(rest, base);
    let (var, var_span) = assigned(&mut cursor)?;
    let op = [AssignOp::Add, AssignOp::Sub, AssignOp::Mul, AssignOp::Set]
        .into_iter()
        .find(|op| cursor.eat(op.symbol()))
        .ok_or_else(|| Problem::new(cursor.here(), "expected `=`, `+=`, `-=` or `*=`"))?;
    if op == AssignOp::Set && cursor.peek() == Some('=') {
        return Err(Problem::new(
            cursor.here(),
            "`@set` assigns with a single `=`",
        ));
    }
    let value = expression(cursor.rest(), cursor.offset())?;
    Ok(Directive::Set {
        var,
        var_span: Trivia(var_span),
        op,
        value,
    })
}

fn parse_jump(rest: &str, base: usize) -> Result<Directive> {
    let trimmed = rest.trim();
    let start = base + (rest.len() - rest.trim_start().len());
    let span = Span::new(start, start + trimmed.len());
    if !trimmed.contains('#') {
        let help = format!("write `@jump #{trimmed}`");
        return Err(match trimmed {
            "" => Problem::new(span, "expected a jump target"),
            _ => Problem::new(span, "a jump target needs `#` before its label").help(help),
        });
    }
    Ok(Directive::Jump(label_target(trimmed, span)?))
}

/// Reads `#label` or `scene#label`.
fn label_target(text: &str, span: Span) -> Result<JumpTarget> {
    let (scene, label) = text.split_once('#').unwrap_or_default();
    if !scene.is_empty() {
        check_id(scene, span, "scene")?;
    }
    check_id(label, span, "label")?;
    Ok(JumpTarget {
        scene: (!scene.is_empty()).then(|| scene.to_owned()),
        label: label.to_owned(),
    })
}

fn parse_call(rest: &str, base: usize) -> Result<Directive> {
    let mut cursor = Cursor::new(rest, base);
    cursor.skip_spaces();
    let start = cursor.offset();
    let target = cursor.take_while(|c| is_id(c) || matches!(c, ':' | '#'));
    let target = target.to_owned();
    let span = cursor.span_from(start);
    let label = target.contains('#');
    let label = label.then(|| label_target(&target, span)).transpose()?;
    let valid = target.split_once(':').is_some_and(|(kind, name)| {
        matches!(kind, "ui" | "logic") && !name.is_empty() && name.chars().all(is_ident)
    });
    if !valid && label.is_none() {
        return Err(Problem::new(
            span,
            "a call target is `#label`, `scene#label`, `ui:Name` or `logic:Name`",
        ));
    }
    cursor.skip_spaces();
    let mut args: Vec<(String, Expr)> = Vec::new();
    if cursor.peek() == Some('(') {
        let open = cursor.offset();
        let inside_base = open + 1;
        let close = matching_paren(cursor.rest())
            .ok_or_else(|| Problem::new(cursor.span_from(open).to(cursor.here()), "missing `)`"))?;
        let inside = &cursor.rest()[1..close];
        for (offset, part) in split_top_level(inside, ',') {
            if part.trim().is_empty() {
                if inside.trim().is_empty() {
                    break;
                }
                let at = inside_base + offset;
                return Err(Problem::new(
                    Span::new(at, at + part.len()),
                    "expected an argument",
                ));
            }
            let mut arg = Cursor::new(part, inside_base + offset);
            arg.skip_spaces();
            let name_start = arg.offset();
            let name = arg.take_while(is_ident).to_owned();
            let name_span = arg.span_from(name_start);
            arg.skip_spaces();
            if name.is_empty() || arg.rest().starts_with("==") || !arg.eat("=") {
                let at = arg.span_from(name_start).to(arg.here());
                return Err(Problem::new(at, "call arguments are named: `name=value`"));
            }
            if args.iter().any(|(known, _)| *known == name) {
                return Err(Problem::new(name_span, format!("`{name}` is given twice")));
            }
            args.push((name, expression(arg.rest(), arg.offset())?));
        }
        cursor.advance(close + 1);
    }
    cursor.skip_spaces();
    let mut bind = None;
    if cursor.eat("->") {
        cursor.skip_spaces();
        let start = cursor.offset();
        let var = cursor.take_while(|c| is_ident(c) || c == '.');
        if !is_var_path(var) {
            let span = cursor.span_from(start).to(cursor.here());
            return Err(Problem::new(
                span,
                "expected the variable that receives the result",
            ));
        }
        bind = Some(var.to_owned());
        cursor.skip_spaces();
    }
    if !cursor.at_end() {
        let start = cursor.offset();
        return Err(Problem::new(
            Span::new(start, start + cursor.rest().trim_end().len()),
            "unexpected text after the call",
        ));
    }
    Ok(match label {
        Some(target) => Directive::CallLabel(LabelCall { target, args, bind }),
        None => Directive::Call(CallDirective { target, args, bind }),
    })
}

/// The offset of the `)` closing the `(` that `text` starts with.
fn matching_paren(text: &str) -> Option<usize> {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in text.char_indices() {
        if quoted {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Reads `0.8s` or `800ms` as milliseconds.
pub(crate) fn parse_duration(text: &str, span: Span) -> Result<u32> {
    let (number, factor) = if let Some(number) = text.strip_suffix("ms") {
        (number, 1.0)
    } else if let Some(number) = text.strip_suffix('s') {
        (number, 1000.0)
    } else {
        return Err(Problem::new(span, format!("`{text}` is not a duration"))
            .help("durations have a unit: `0.8s` or `800ms`"));
    };
    let ms = decimal(number).map(|n| (n * factor).round());
    match ms {
        Some(ms) if ms <= 3_600_000.0 => Ok(ms as u32),
        Some(_) => Err(Problem::new(span, "a duration is at most one hour")),
        None => Err(Problem::new(span, format!("`{text}` is not a duration"))
            .help("durations look like `0.8s` or `800ms`")),
    }
}

/// The milliseconds of `0.8s` or `800ms`, as scripts and data files write a
/// duration.
pub fn duration_ms(text: &str) -> Option<u32> {
    parse_duration(text, Span::default()).ok()
}

/// Reads an unsigned decimal number, rejecting `f64::from_str`'s other forms
/// (`inf`, `nan`, exponents).
fn decimal(text: &str) -> Option<f64> {
    let plain = !text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || c == '.');
    plain.then(|| text.parse().ok()).flatten()
}

/// Reads a decimal number with an optional sign.
pub(crate) fn signed_decimal(text: &str) -> Option<f64> {
    match text.strip_prefix('-') {
        Some(rest) => decimal(rest).map(|n| -n),
        None => decimal(text.strip_prefix('+').unwrap_or(text)),
    }
}

fn check_id(id: &str, span: Span, what: &str) -> Result<()> {
    if !id.is_empty() && id.chars().all(is_id) {
        return Ok(());
    }
    Err(
        Problem::new(span, format!("`{id}` is not a valid {what} id"))
            .help("ids use letters, digits, `_`, `-` and `.`"),
    )
}

/// Checks an id that may have variables in it, such as `{{mood}}`.
fn check_open_id(id: &str, span: Span, what: &str) -> Result<()> {
    let plain = fill_name(id, |_| "x".to_owned());
    if plain.contains(['{', '}']) {
        let problem = Problem::new(span, format!("`{id}` is not a valid {what} id"));
        return Err(problem.help(OPEN));
    }
    check_id(&plain, span, what)
}

/// How variables are written in names.
const OPEN: &str = "a variable in a name is written `{{mood}}`, without spaces";

fn check_name(name: &str, span: Span, what: &str, known: &[&'static str]) -> Result<()> {
    if known.contains(&name) {
        return Ok(());
    }
    let problem = Problem::new(span, format!("unknown {what} `{name}`"));
    Err(match did_you_mean(name, known.iter().copied()) {
        Some(close) => problem.help(format!("did you mean `{close}`?")),
        None => problem.help(format!("use one of {}", known.join(", "))),
    })
}

/// Checks the key of an asset, which may have variables in it.
fn check_key(key: &str, span: Span) -> Result<()> {
    let plain = fill_name(key, |_| "x".to_owned());
    if plain.chars().all(is_key) && !plain.split('/').any(|s| matches!(s, "" | "." | "..")) {
        return Ok(());
    }
    let problem = Problem::new(span, format!("`{key}` is not a valid asset key"));
    Err(problem.help(match plain.contains(['{', '}']) {
        true => OPEN,
        false => "keys use letters, digits, `_`, `-`, `.` and `/` between folders",
    }))
}

/// A bare word of a directive's arguments, or the text of a named value.
#[derive(Debug, Clone, Copy)]
struct Word<'a> {
    text: &'a str,
    span: Span,
}

/// The arguments of a directive, taken out one by one; what is left over
/// when the directive is complete is an error.
struct Args<'a> {
    at: Span,
    words: Vec<Word<'a>>,
    strings: Vec<(String, Span)>,
    named: Vec<(Word<'a>, Word<'a>)>,
    known: Vec<&'static str>,
}

impl<'a> Args<'a> {
    fn scan(at: Span, text: &'a str, base: usize) -> Result<Self> {
        let mut args = Args {
            at,
            words: Vec::new(),
            strings: Vec::new(),
            named: Vec::new(),
            known: Vec::new(),
        };
        let mut cursor = Cursor::new(text, base);
        loop {
            cursor.skip_spaces();
            let start = cursor.offset();
            match cursor.peek() {
                None => return Ok(args),
                Some('"') => {
                    let value = cursor
                        .string()
                        .map_err(|(span, message)| Problem::new(span, message))?;
                    args.strings.push((value, cursor.span_from(start)));
                }
                Some(_) => {
                    let text = cursor.take_while(|c| !c.is_whitespace() && !"=\"(".contains(c));
                    let word = Word {
                        text,
                        span: cursor.span_from(start),
                    };
                    if !cursor.eat("=") {
                        if text.is_empty() {
                            let here = cursor.here();
                            let c = cursor.peek().unwrap_or_default();
                            return Err(Problem::new(here, format!("unexpected `{c}`")));
                        }
                        args.words.push(word);
                        continue;
                    }
                    let value = Self::value(&mut cursor)?;
                    if value.text.is_empty() {
                        return Err(Problem::new(word.span, format!("`{text}=` has no value")));
                    }
                    if args.named.iter().any(|(name, _)| name.text == text) {
                        return Err(Problem::new(word.span, format!("`{text}` is given twice")));
                    }
                    args.named.push((word, value));
                }
            }
        }
    }

    /// The text of a named value: up to a space outside parentheses.
    fn value(cursor: &mut Cursor<'a>) -> Result<Word<'a>> {
        let start = cursor.offset();
        let rest = cursor.rest();
        let head = rest
            .find(|c: char| c.is_whitespace() || c == '(')
            .unwrap_or(rest.len());
        let len = if rest[head..].starts_with('(') {
            let close = matching_paren(&rest[head..])
                .ok_or_else(|| Problem::new(Span::new(start, start + rest.len()), "missing `)`"))?;
            head + close + 1
        } else {
            head
        };
        cursor.advance(len);
        Ok(Word {
            text: &rest[..len],
            span: cursor.span_from(start),
        })
    }

    fn is_empty(&self) -> bool {
        self.words.is_empty() && self.strings.is_empty() && self.named.is_empty()
    }

    /// The next positional word.
    fn word(&mut self, what: &str) -> Result<Word<'a>> {
        if self.words.is_empty() {
            return Err(Problem::new(self.at, format!("expected {what}")));
        }
        Ok(self.words.remove(0))
    }

    fn id(&mut self, what: &str) -> Result<String> {
        let word = self.word(what)?;
        check_id(word.text, word.span, "").map_err(|_| {
            Problem::new(word.span, format!("expected {what}, found `{}`", word.text))
        })?;
        Ok(word.text.to_owned())
    }

    fn key(&mut self, what: &str) -> Result<String> {
        let word = self.word(what)?;
        check_key(word.text, word.span)?;
        Ok(word.text.to_owned())
    }

    /// The quoted string, when there is one.
    fn string(&mut self) -> Option<String> {
        (!self.strings.is_empty()).then(|| self.strings.remove(0).0)
    }

    fn flag(&mut self, name: &'static str) -> bool {
        self.known.push(name);
        let found = self.words.iter().position(|word| word.text == name);
        found.inspect(|&i| {
            self.words.remove(i);
        });
        found.is_some()
    }

    fn take_named(&mut self, name: &'static str) -> Option<Word<'a>> {
        self.known.push(name);
        let index = self
            .named
            .iter()
            .position(|(known, _)| known.text == name)?;
        Some(self.named.remove(index).1)
    }

    /// The id given as `name=`.
    fn named_id(&mut self, name: &'static str) -> Result<Option<String>> {
        self.take_named(name)
            .map(|word| check_id(word.text, word.span, name).map(|()| word.text.to_owned()))
            .transpose()
    }

    /// The key of an asset given as `name=`.
    fn named_key(&mut self, name: &'static str) -> Result<Option<String>> {
        self.take_named(name)
            .map(|word| check_key(word.text, word.span).map(|()| word.text.to_owned()))
            .transpose()
    }

    /// How something is drawn; `blends` where it says how it lies over the
    /// rest, too.
    fn look(&mut self, blends: bool) -> Result<Look> {
        let tint = self.take_named("tint").map(|word| match word.text {
            NO_TINT => Ok(NO_TINT.to_owned()),
            color if is_color(color) => Ok(color.to_ascii_lowercase()),
            _ => Err(Problem::new(
                word.span,
                "a `tint` is a color such as `#ffcc88`, or `none`",
            )),
        });
        Ok(Look {
            rotate: self.number("rotate", -3600.0, 3600.0)?,
            opacity: self.number("opacity", 0.0, 1.0)?,
            tint: tint.transpose()?,
            blend: match blends {
                true => self.one_of("blend", &BLENDS)?,
                false => None,
            },
        })
    }

    /// Where a sound comes from, and how dull it is.
    fn tone(&mut self) -> Result<Tone> {
        Ok(Tone {
            pan: self.number("pan", -1.0, 1.0)?,
            lowpass: self.number("lowpass", 20.0, 20_000.0)?,
        })
    }

    /// The id given as `name=`, which may have variables in it.
    fn open_id(&mut self, name: &'static str) -> Result<Option<String>> {
        self.take_named(name)
            .map(|word| check_open_id(word.text, word.span, name).map(|()| word.text.to_owned()))
            .transpose()
    }

    fn span_of(&self, name: &str) -> Option<Span> {
        self.named
            .iter()
            .find(|(known, _)| known.text == name)
            .map(|(_, value)| value.span)
    }

    fn bool(&mut self, name: &'static str) -> Result<Option<bool>> {
        self.take_named(name)
            .map(|word| match word.text {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(Problem::new(
                    word.span,
                    format!("`{name}` is `true` or `false`"),
                )),
            })
            .transpose()
    }

    fn number(&mut self, name: &'static str, min: f64, max: f64) -> Result<Option<f64>> {
        self.take_named(name)
            .map(|word| match signed_decimal(word.text) {
                Some(n) if (min..=max).contains(&n) => Ok(n),
                Some(_) if max == f64::MAX => Err(Problem::new(
                    word.span,
                    format!("`{name}` is at least {min}"),
                )),
                Some(_) => Err(Problem::new(
                    word.span,
                    format!("`{name}` is between {min} and {max}"),
                )),
                None => Err(Problem::new(word.span, format!("`{name}` is a number"))),
            })
            .transpose()
    }

    fn integer(&mut self, name: &'static str) -> Result<Option<i32>> {
        self.take_named(name)
            .map(|word| {
                word.text
                    .parse()
                    .map_err(|_| Problem::new(word.span, format!("`{name}` is an integer")))
            })
            .transpose()
    }

    fn duration(&mut self, name: &'static str) -> Result<Option<u32>> {
        self.take_named(name)
            .map(|word| parse_duration(word.text, word.span))
            .transpose()
    }

    fn one_of(&mut self, name: &'static str, known: &[&'static str]) -> Result<Option<String>> {
        self.take_named(name)
            .map(|word| {
                check_name(word.text, word.span, name, known).map(|()| word.text.to_owned())
            })
            .transpose()
    }

    /// How a backdrop changes. A game may bring the one that is named: only the
    /// check of the project knows.
    fn transition(&mut self) -> Result<Option<Animation>> {
        self.named_animation("transition", |word| {
            check_id(word.text, word.span, "transition")
        })
    }

    fn animation(
        &mut self,
        name: &'static str,
        known: &[&'static str],
    ) -> Result<Option<Animation>> {
        self.named_animation(name, |word| check_name(word.text, word.span, name, known))
    }

    fn named_animation(
        &mut self,
        name: &'static str,
        check: impl Fn(Word<'_>) -> Result<()>,
    ) -> Result<Option<Animation>> {
        self.take_named(name)
            .map(|word| {
                let (animation, duration) = split_call(word)?;
                check(animation)?;
                let (mask, duration) = match animation.text {
                    RULE => {
                        let (mask, duration) = rule(word.span, duration)?;
                        (Some(mask), duration)
                    }
                    _ => (None, duration),
                };
                let duration_ms = duration
                    .map(|d| parse_duration(d.text, d.span))
                    .transpose()?;
                Ok(Animation {
                    name: animation.text.to_owned(),
                    mask,
                    duration_ms,
                })
            })
            .transpose()
    }

    fn shake(&mut self) -> Result<Option<(f64, Option<u32>)>> {
        self.take_named("shake")
            .map(|word| {
                let (intensity, duration) = split_call(word)?;
                let value = signed_decimal(intensity.text)
                    .filter(|n| (0.0..=1.0).contains(n))
                    .ok_or_else(|| {
                        Problem::new(intensity.span, "a shake's intensity is between 0 and 1")
                    })?;
                Ok((
                    value,
                    duration
                        .map(|d| parse_duration(d.text, d.span))
                        .transpose()?,
                ))
            })
            .transpose()
    }

    fn point(&mut self, name: &'static str) -> Result<Option<(f64, f64)>> {
        self.take_named(name)
            .map(|word| {
                parse_point(word.text, -1.0, 1.0).ok_or_else(|| {
                    let message = format!("`{name}` is a point such as `(0.1, -0.05)`");
                    Problem::new(word.span, message)
                })
            })
            .transpose()
    }

    fn placement(&mut self) -> Result<Option<Placement>> {
        self.take_named("at")
            .map(|word| {
                if word.text.starts_with('(') {
                    // A little outside the stage is fine for entrances; pixel
                    // coordinates are a mistake worth reporting.
                    return parse_point(word.text, -1.0, 2.0)
                        .map(|(x, y)| Placement::Point(x, y))
                        .ok_or_else(|| {
                            Problem::new(word.span, "a position is written `(x, y)`, from 0 to 1")
                        });
                }
                check_name(word.text, word.span, "slot", &Slot::ALL.map(Slot::name))?;
                Slot::ALL
                    .into_iter()
                    .find(|slot| slot.name() == word.text)
                    .map(Placement::Slot)
                    .ok_or_else(|| Problem::new(word.span, "unknown slot"))
            })
            .transpose()
    }

    /// Reports whatever the directive did not take.
    fn finish(self) -> Result<()> {
        let unknown = self
            .named
            .iter()
            .map(|(name, _)| *name)
            .chain(self.words.iter().copied())
            .min_by_key(|word| word.span.start);
        if let Some(word) = unknown {
            let problem = Problem::new(word.span, format!("unexpected `{}`", word.text));
            return Err(match did_you_mean(word.text, self.known.iter().copied()) {
                Some(known) if known != word.text => {
                    problem.help(format!("did you mean `{known}`?"))
                }
                _ => problem,
            });
        }
        match self.strings.first() {
            Some((_, span)) => Err(Problem::new(*span, "unexpected string")),
            None => Ok(()),
        }
    }
}

/// Splits `name(argument)`; the argument is `None` without parentheses.
fn split_call(word: Word<'_>) -> Result<(Word<'_>, Option<Word<'_>>)> {
    let Some(open) = word.text.find('(') else {
        return Ok((word, None));
    };
    let start = word.span.start;
    let inside = &word.text[open + 1..word.text.len() - 1];
    let argument = inside.trim();
    let at = start + open + 1 + (inside.len() - inside.trim_start().len());
    if argument.is_empty() {
        return Err(Problem::new(
            word.span,
            "expected a duration in the parentheses",
        ));
    }
    Ok((
        Word {
            text: &word.text[..open],
            span: Span::new(start, start + open),
        },
        Some(Word {
            text: argument,
            span: Span::new(at, at + argument.len()),
        }),
    ))
}

/// Reads what is in the parentheses of `rule("mask", 0.8s)`: the picture's
/// key, and the duration if there is one.
fn rule(at: Span, arguments: Option<Word<'_>>) -> Result<(String, Option<Word<'_>>)> {
    let usage = |span| {
        Problem::new(span, "a rule needs a picture to follow")
            .help("such as `rule(\"masks/clock.png\", 0.8s)`")
    };
    let word = arguments.ok_or_else(|| usage(at))?;
    let mut cursor = Cursor::new(word.text, word.span.start);
    if cursor.peek() != Some('"') {
        return Err(usage(word.span));
    }
    let mask = cursor
        .string()
        .map_err(|(span, message)| Problem::new(span, message))?;
    check_key(&mask, cursor.span_from(word.span.start))?;
    cursor.skip_spaces();
    if cursor.peek().is_none() {
        return Ok((mask, None));
    }
    if !cursor.eat(",") {
        return Err(usage(cursor.here()));
    }
    cursor.skip_spaces();
    let start = cursor.offset();
    let text = cursor.rest();
    let span = Span::new(start, start + text.len());
    Ok((mask, Some(Word { text, span })))
}

/// Reads `(x, y)`, both between `min` and `max`.
fn parse_point(text: &str, min: f64, max: f64) -> Option<(f64, f64)> {
    let (x, y) = text.strip_prefix('(')?.strip_suffix(')')?.split_once(',')?;
    let read = |n: &str| signed_decimal(n.trim()).filter(|n| (min..=max).contains(n));
    Some((read(x)?, read(y)?))
}
