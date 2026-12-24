//! The canonical formatter.
//!
//! Formatting normalizes spacing, option order and number forms. It keeps
//! comments, frozen ids, the frontmatter, source that did not parse and
//! single blank lines between directives, so a scene survives a round trip
//! through an editor working on the tree.

use std::fmt::Write;

use crate::{
    ast::{
        Action, Animation, Block, BlockKind, ChoiceOption, Dialogue, Directive, Inline, InlineKind,
        Look, Placement, SceneAst, StopTarget, Tone,
    },
    expr::{Expr, ExprKind, UnaryOp},
    scan::quote,
    value::Value,
};

/// Writes `ast` in canonical form, ending in one newline.
pub fn format_scene(ast: &SceneAst) -> String {
    let mut out = String::new();
    if let Some(frontmatter) = &ast.frontmatter {
        out.push_str("---\n");
        if !frontmatter.raw.is_empty() {
            out.push_str(&frontmatter.raw);
            out.push('\n');
        }
        out.push_str("---\n");
    }
    blocks(&mut out, &ast.preamble, 0);
    for label in &ast.labels {
        if !label.implicit {
            separate(&mut out);
            out.push_str("## ");
            out.push_str(&label.id);
            if let Some(title) = &label.title {
                let _ = write!(out, " | {title}");
            }
            out.push('\n');
        }
        separate(&mut out);
        blocks(&mut out, &label.body, 0);
    }
    let length = out.trim_end_matches('\n').len();
    out.truncate(length);
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Leaves one blank line at the end of `out`, unless it is empty.
fn separate(out: &mut String) {
    if !out.is_empty() && !out.ends_with("\n\n") {
        out.push('\n');
    }
}

fn blocks(out: &mut String, blocks: &[Block], depth: usize) {
    let indent = "  ".repeat(depth);
    let mut previous: Option<&Block> = None;
    for block in blocks {
        let needs_blank = match previous {
            // Content follows an `@if` line directly; a heading or the
            // frontmatter is separated from what follows.
            None => depth == 0,
            Some(previous) => {
                *block.blank_before || is_paragraph(previous) || is_menu(previous, block)
            }
        };
        if needs_blank {
            separate(out);
        }
        if let Some(id) = &block.id {
            let _ = writeln!(out, "{indent}<!-- @id {} -->", id.id);
        }
        write_block(out, block, &indent, depth);
        previous = Some(block);
    }
}

/// Whether the block is a paragraph, which a blank line must end.
fn is_paragraph(block: &Block) -> bool {
    matches!(
        block.kind,
        BlockKind::Dialogue(_) | BlockKind::Narration(_) | BlockKind::Invalid(_)
    )
}

/// Whether a menu needs a blank line to stand apart from its neighbor.
fn is_menu(previous: &Block, block: &Block) -> bool {
    matches!(previous.kind, BlockKind::Choice(_)) && !matches!(block.kind, BlockKind::Comment(_))
}

fn write_block(out: &mut String, block: &Block, indent: &str, depth: usize) {
    let trailing = |comment: &Option<String>| match comment {
        Some(comment) => format!(" <!-- {comment} -->"),
        None => String::new(),
    };
    match &block.kind {
        BlockKind::Comment(text) => {
            let _ = writeln!(out, "{indent}<!-- {text} -->");
        }
        BlockKind::Directive(directive) => {
            let line = format_directive(directive);
            let _ = writeln!(out, "{indent}{line}{}", trailing(&block.trailing_comment));
        }
        BlockKind::Dialogue(dialogue) => {
            let (speaker, words) = (format_speaker(dialogue), format_line(&dialogue.text));
            write_lines(out, &format!("{speaker} {words}"), indent);
        }
        BlockKind::Narration(text) => {
            let text = inline_text(text, Context::Narration);
            write_lines(out, &text, indent);
        }
        BlockKind::Invalid(raw) => write_lines(out, raw, indent),
        BlockKind::If(block) => {
            for (i, branch) in block.branches.iter().enumerate() {
                let head = match (&branch.condition, i) {
                    (Some(condition), 0) => format!("@if {}", format_expr(condition)),
                    (Some(condition), _) => format!("@elif {}", format_expr(condition)),
                    (None, _) => "@else".to_owned(),
                };
                let _ = writeln!(out, "{indent}{head}{}", trailing(&branch.trailing_comment));
                blocks(out, &branch.body, depth + 1);
            }
            let _ = writeln!(out, "{indent}@endif{}", trailing(&block.end_comment));
        }
        BlockKind::Choice(choice) => {
            let limit = choice.limit.map_or_else(String::new, |limit| {
                let timeout = format_duration(limit.timeout_ms);
                format!(" timeout={timeout} default={}", limit.default + 1)
            });
            let comment = trailing(&block.trailing_comment);
            let _ = writeln!(out, "{indent}@choice{limit}{comment}");
            for option in &choice.options {
                for comment in &option.leading_comments {
                    let _ = writeln!(out, "{indent}<!-- {comment} -->");
                }
                let line = option_text(option);
                let _ = writeln!(out, "{indent}{line}{}", trailing(&option.trailing_comment));
            }
        }
    }
}

fn write_lines(out: &mut String, text: &str, indent: &str) {
    for line in text.split('\n') {
        let _ = writeln!(out, "{}", format!("{indent}{line}").trim_end());
    }
}

/// Writes who says a line and how, up to the `:` before the words.
pub fn format_speaker(dialogue: &Dialogue) -> String {
    let mut line = format!("**{}**", dialogue.speaker);
    if let Some(name) = &dialogue.display_as {
        let _ = write!(line, " as {}", quote(name));
    }
    let voice = dialogue.voice.as_ref().map(|key| format!("voice={key}"));
    let parts: Vec<String> = dialogue.expression.iter().cloned().chain(voice).collect();
    if !parts.is_empty() {
        let _ = write!(line, " ({})", parts.join(", "));
    }
    line.push(':');
    line
}

fn option_text(option: &ChoiceOption) -> String {
    let mut line = format!("- {}", inline_text(&option.label, Context::Option));
    if let Some(condition) = &option.condition {
        let _ = write!(line, " [if: {}]", format_expr(condition));
    }
    if let Some(disabled) = &option.disabled_if {
        let _ = write!(line, " [disabled_if: {}", format_expr(&disabled.condition));
        if let Some(hint) = &disabled.hint {
            let _ = write!(line, ", hint: {}", quote(hint));
        }
        line.push(']');
    }
    line.push_str(" ->");
    if !option.actions.is_empty() {
        let _ = write!(line, " {}", format_actions(&option.actions));
    }
    line
}

fn format_actions(actions: &[Action]) -> String {
    let actions: Vec<String> = actions
        .iter()
        .map(|action| format_directive(&action.directive))
        .collect();
    actions.join("; ")
}

/// Where inline text appears, which decides what must be escaped.
#[derive(Clone, Copy, PartialEq)]
enum Context {
    /// Its first line starts a line of the file.
    Narration,
    /// Its first line follows `**Speaker**:`.
    Dialogue,
    /// It is followed by `[if: ...]` or `->`.
    Option,
}

/// Writes inline content as it appears in a paragraph.
pub fn format_inlines(inlines: &[Inline]) -> String {
    inline_text(inlines, Context::Narration)
}

/// Writes inline content as it appears after `**Speaker**:`, where nothing
/// has to be escaped for starting the line.
pub fn format_line(inlines: &[Inline]) -> String {
    inline_text(inlines, Context::Dialogue)
}

/// Writes inline content as it appears in an option of a `@choice`.
pub fn format_option_text(inlines: &[Inline]) -> String {
    inline_text(inlines, Context::Option)
}

fn inline_text(inlines: &[Inline], context: Context) -> String {
    let mut out = String::new();
    write_inlines(&mut out, inlines, context);
    out
}

fn write_inlines(out: &mut String, inlines: &[Inline], context: Context) {
    for inline in inlines {
        match &inline.kind {
            InlineKind::Text(text) => write_text(out, text, context),
            InlineKind::Pause(None) => out.push_str("{w}"),
            InlineKind::Pause(Some(ms)) => {
                let _ = write!(out, "{{w={}}}", f64::from(*ms) / 1000.0);
            }
            InlineKind::NoWait => out.push_str("{nw}"),
            InlineKind::Speed(factor, children) => {
                let _ = write!(out, "{{speed={factor}}}");
                write_inlines(out, children, context);
                out.push_str("{/speed}");
            }
            InlineKind::Shake(children) => {
                out.push_str("{shake}");
                write_inlines(out, children, context);
                out.push_str("{/shake}");
            }
            InlineKind::Wave(children) => {
                out.push_str("{wave}");
                write_inlines(out, children, context);
                out.push_str("{/wave}");
            }
            InlineKind::Color(color, children) => {
                let _ = write!(out, "{{color={color}}}");
                write_inlines(out, children, context);
                out.push_str("{/color}");
            }
            InlineKind::Size(factor, children) => {
                let _ = write!(out, "{{size={factor}}}");
                write_inlines(out, children, context);
                out.push_str("{/size}");
            }
            InlineKind::Bold(children) => {
                out.push_str("{b}");
                write_inlines(out, children, context);
                out.push_str("{/b}");
            }
            InlineKind::Italic(children) => {
                out.push_str("{i}");
                write_inlines(out, children, context);
                out.push_str("{/i}");
            }
            InlineKind::Font(name, children) => {
                let _ = write!(out, "{{font={name}}}");
                write_inlines(out, children, context);
                out.push_str("{/font}");
            }
            InlineKind::Ruby { base, text } => {
                let _ = write!(out, "{{ruby:{base}|{text}}}");
            }
            InlineKind::Term { key, text } => {
                let _ = write!(out, "{{term:{key}|{text}}}");
            }
            InlineKind::Do(actions) => {
                let _ = write!(out, "{{do: {}}}", format_actions(actions));
            }
            InlineKind::Var(path) => {
                let _ = write!(out, "{{{{{path}}}}}");
            }
            InlineKind::Comment(text) => {
                let _ = write!(out, "<!-- {text} -->");
            }
        }
    }
}

/// Writes literal text, escaping what would read as markup.
fn write_text(out: &mut String, text: &str, context: Context) {
    for (i, c) in text.char_indices() {
        let rest = &text[i..];
        let line_start = out.ends_with('\n') || (out.is_empty() && context == Context::Narration);
        let escape = match c {
            '\\' | '{' => true,
            '<' => rest.starts_with("<!--"),
            '@' | '#' => line_start,
            '*' => line_start && rest.starts_with("**"),
            '-' if context == Context::Option => rest.starts_with("->"),
            '-' => line_start && (rest.starts_with("- ") || rest.starts_with("---")),
            '[' => context == Context::Option,
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
}

/// Writes `directive` as one line, starting with `@`.
pub fn format_directive(directive: &Directive) -> String {
    let mut line = Line(format!("@{}", directive.name()));
    match directive {
        Directive::Bg {
            key,
            description,
            transition,
            wait,
        } => {
            line.word(key);
            line.string(description);
            line.animation("transition", transition);
            line.flag("wait", *wait);
        }
        Directive::Cg {
            key,
            description,
            transition,
            unlock,
            wait,
        } => {
            line.word(key);
            line.string(description);
            line.animation("transition", transition);
            line.option("unlock", unlock);
            line.flag("wait", *wait);
        }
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
        } => {
            match expression {
                Some(expression) => line.word(&format!("{character}/{expression}")),
                None => line.word(character),
            }
            line.option("outfit", outfit);
            line.option("pose", pose);
            line.placement(at);
            line.option("scale", scale);
            line.option("flip", flip);
            line.option("z", z);
            line.look(look);
            line.animation("enter", enter);
            line.flag("wait", *wait);
        }
        Directive::Move {
            character,
            at,
            scale,
            look,
            duration_ms,
            ease,
            wait,
        } => {
            line.word(character);
            line.placement(at);
            line.option("scale", scale);
            line.look(look);
            line.duration("duration", duration_ms);
            line.option("ease", ease);
            line.flag("wait", *wait);
        }
        Directive::Hide {
            character,
            exit,
            wait,
        } => {
            line.word(character.as_deref().unwrap_or("all"));
            line.animation("exit", exit);
            line.flag("wait", *wait);
        }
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
            exit,
            wait,
        } => {
            line.word(key.as_deref().unwrap_or("all"));
            line.string(description);
            line.flag("clear", *clear);
            line.placement(at);
            line.option("size", size);
            line.option("flip", flip);
            line.option("z", z);
            line.look(look);
            line.animation("enter", enter);
            line.duration("duration", duration_ms);
            line.option("ease", ease);
            line.animation("exit", exit);
            line.flag("wait", *wait);
        }
        Directive::Animate {
            on,
            animation,
            wait,
        } => {
            line.word(&on.to_string());
            line.word(animation.as_deref().unwrap_or("stop"));
            line.flag("wait", *wait);
        }
        Directive::Camera {
            zoom,
            pan,
            roll,
            shake,
            duration_ms,
            reset,
            wait,
        } => {
            line.option("zoom", zoom);
            line.option("pan", &pan.map(|(x, y)| format!("({x}, {y})")));
            line.option("roll", roll);
            line.option(
                "shake",
                &shake.map(|(intensity, duration)| match duration {
                    Some(ms) => format!("{intensity}({})", format_duration(ms)),
                    None => intensity.to_string(),
                }),
            );
            line.duration("duration", duration_ms);
            line.flag("reset", *reset);
            line.flag("wait", *wait);
        }
        Directive::Fx {
            effect,
            intensity,
            duration_ms,
            clear,
            on,
        } => {
            line.word(effect);
            line.option("on", on);
            line.option("intensity", intensity);
            line.duration("duration", duration_ms);
            line.flag("clear", *clear);
        }
        Directive::Video {
            key,
            skippable,
            looped,
        } => {
            line.word(key);
            line.option("skippable", skippable);
            line.option("loop", looped);
        }
        Directive::Bgm {
            key,
            next,
            fade_ms,
            volume,
            tone,
            loop_start,
            loop_end,
        } => {
            line.word(key);
            line.option("next", next);
            line.duration("fade", fade_ms);
            line.option("volume", volume);
            line.tone(tone);
            line.option("loop_start", loop_start);
            line.option("loop_end", loop_end);
        }
        Directive::Bgs {
            id,
            key,
            fade_ms,
            volume,
            tone,
        } => {
            line.word(id);
            line.word(key);
            line.duration("fade", fade_ms);
            line.option("volume", volume);
            line.tone(tone);
        }
        Directive::Se {
            key,
            volume,
            rate,
            tone,
            looped,
            fade_ms,
        } => {
            line.word(key);
            line.option("volume", volume);
            line.option("rate", rate);
            line.tone(tone);
            line.flag("loop", *looped);
            line.duration("fade", fade_ms);
        }
        Directive::Voice { key, character } => {
            line.word(key);
            line.option("char", character);
        }
        Directive::Stop { target, fade_ms } => {
            match target {
                StopTarget::Bgm => line.word("bgm"),
                StopTarget::Bgs(None) => line.word("bgs"),
                StopTarget::Bgs(Some(id)) => line.word(&format!("bgs:{id}")),
                StopTarget::Se(None) => line.word("se"),
                StopTarget::Se(Some(key)) => line.word(&format!("se:{key}")),
                StopTarget::Voice => line.word("voice"),
                StopTarget::All => line.word("all"),
            }
            line.duration("fade", fade_ms);
        }
        Directive::Mode { mode, own } => {
            line.word(mode.name());
            line.option("as", own);
        }
        Directive::Hud { visible } => line.word(if *visible { "show" } else { "hide" }),
        Directive::Wait { duration_ms, lock } => {
            line.word(&format_duration(*duration_ms));
            line.flag("lock", *lock);
        }
        Directive::Set { var, op, value, .. } => {
            line.word(var);
            line.word(op.symbol());
            line.word(&format_expr(value));
        }
        Directive::Local { var, value, .. } => {
            line.word(var);
            line.word("=");
            line.word(&format_expr(value));
        }
        Directive::Random { var, low, high, .. } => {
            line.word(var);
            line.word("=");
            line.word(&format!("{}..{}", format_expr(low), format_expr(high)));
        }
        Directive::Jump(target) => line.word(&target.to_string()),
        Directive::Call(call) => {
            line.word(&format!("{}({})", call.target, arguments(&call.args)));
            line.bind(&call.bind);
        }
        Directive::CallLabel(call) => {
            match call.args.is_empty() {
                true => line.word(&call.target.to_string()),
                false => line.word(&format!("{}({})", call.target, arguments(&call.args))),
            }
            line.bind(&call.bind);
        }
        Directive::Ending { id, title } => {
            line.word(id);
            line.string(title);
        }
        Directive::Return { value } => {
            if let Some(value) = value {
                line.word(&format_expr(value));
            }
        }
        Directive::Custom(custom) => {
            for (name, value) in &custom.args {
                line.word(&format!("{name}={value}"));
            }
        }
    }
    line.0
}

fn arguments(args: &[(String, Expr)]) -> String {
    let args = args.iter();
    let args = args.map(|(name, value)| format!("{name}={}", format_expr(value)));
    args.collect::<Vec<_>>().join(", ")
}

struct Line(String);

impl Line {
    fn word(&mut self, word: &str) {
        self.0.push(' ');
        self.0.push_str(word);
    }

    fn string(&mut self, value: &Option<String>) {
        if let Some(value) = value {
            self.word(&quote(value));
        }
    }

    fn flag(&mut self, name: &str, set: bool) {
        if set {
            self.word(name);
        }
    }

    /// Writes the variable that takes the result of a call.
    fn bind(&mut self, var: &Option<String>) {
        if let Some(var) = var {
            self.word("->");
            self.word(var);
        }
    }

    fn option(&mut self, name: &str, value: &Option<impl std::fmt::Display>) {
        if let Some(value) = value {
            let _ = write!(self.0, " {name}={value}");
        }
    }

    fn duration(&mut self, name: &str, ms: &Option<u32>) {
        self.option(name, &ms.map(format_duration));
    }

    fn animation(&mut self, name: &str, animation: &Option<Animation>) {
        let text = animation.as_ref().map(|animation| {
            let mask = animation.mask.as_deref().map(quote);
            let time = animation.duration_ms.map(format_duration);
            match (mask, time) {
                (None, None) => animation.name.clone(),
                (mask, time) => {
                    let arguments: Vec<_> = mask.into_iter().chain(time).collect();
                    format!("{}({})", animation.name, arguments.join(", "))
                }
            }
        });
        self.option(name, &text);
    }

    fn look(&mut self, look: &Look) {
        self.option("rotate", &look.rotate);
        self.option("opacity", &look.opacity);
        self.option("tint", &look.tint);
        self.option("blend", &look.blend);
    }

    fn tone(&mut self, tone: &Tone) {
        self.option("pan", &tone.pan);
        self.option("lowpass", &tone.lowpass);
    }

    fn placement(&mut self, at: &Option<Placement>) {
        let text = at.map(|at| match at {
            Placement::Slot(slot) => slot.name().to_owned(),
            Placement::Point(x, y) => format!("({x}, {y})"),
        });
        self.option("at", &text);
    }
}

/// Writes a duration as scripts and data files have it: `0.8s`.
pub fn format_duration(ms: u32) -> String {
    format!("{}s", f64::from(ms) / 1000.0)
}

/// Writes `expr` with the parentheses its structure needs and no others.
pub fn format_expr(expr: &Expr) -> String {
    let mut out = String::new();
    write_expr(&mut out, expr);
    out
}

fn write_expr(out: &mut String, expr: &Expr) {
    match &expr.kind {
        ExprKind::Literal(value) => write_literal(out, value),
        ExprKind::Var(path) => out.push_str(path),
        ExprKind::List(items) => {
            out.push('[');
            write_list(out, items);
            out.push(']');
        }
        ExprKind::Call { function, args } => {
            out.push_str(function.name());
            out.push('(');
            write_list(out, args);
            out.push(')');
        }
        ExprKind::Unary { op, operand } => {
            out.push(if *op == UnaryOp::Not { '!' } else { '-' });
            write_operand(
                out,
                operand,
                matches!(operand.kind, ExprKind::Binary { .. }),
            );
        }
        ExprKind::Binary { op, left, right } => {
            // Operators are left associative: `a - (b - c)` keeps its parentheses.
            let binds = |side: &Expr| match &side.kind {
                ExprKind::Binary { op, .. } => op.precedence(),
                _ => u8::MAX,
            };
            write_operand(out, left, binds(left) < op.precedence());
            let _ = write!(out, " {} ", op.symbol());
            write_operand(out, right, binds(right) <= op.precedence());
        }
    }
}

fn write_operand(out: &mut String, expr: &Expr, parenthesized: bool) {
    if parenthesized {
        out.push('(');
    }
    write_expr(out, expr);
    if parenthesized {
        out.push(')');
    }
}

fn write_list(out: &mut String, items: &[Expr]) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_expr(out, item);
    }
}

fn write_literal(out: &mut String, value: &Value) {
    match value {
        Value::String(text) => out.push_str(&quote(text)),
        // `{:?}` keeps the `.0` that makes a whole float a float.
        Value::Float(f) => {
            let _ = write!(out, "{f:?}");
        }
        Value::Bool(_) | Value::Int(_) => {
            let _ = write!(out, "{value}");
        }
        Value::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_literal(out, item);
            }
            out.push(']');
        }
    }
}
