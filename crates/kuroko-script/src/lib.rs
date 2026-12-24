//! The `.scene.md` language: a constrained Markdown screenplay for visual novels.
//!
//! This crate is pure Rust with no UI, windowing or operating system dependency. It provides
//!
//! - [`parse_scene`]: an error-recovering parser producing a [`SceneAst`] with source spans;
//! - [`format_scene`]: the canonical formatter, which preserves comments and frozen beat ids;
//! - [`parse_text`]: the text of a single line with its tags, for translations;
//! - [`expr`]: the safe expression subset (AST, static types and a deterministic evaluator);
//! - [`lint_scene`]: single-file lints on a parsed scene;
//! - [`Diagnostic`]: the stable `KRK-*` diagnostics shared by every Kuroko tool.
//!
//! ```
//! let parsed = kuroko_script::parse_scene("scenes/demo.scene.md", "## start\n\n**Rin**: Hello.\n");
//! assert!(parsed.diagnostics.is_empty());
//! assert_eq!(kuroko_script::format_scene(&parsed.ast), "## start\n\n**Rin**: Hello.\n");
//! ```

pub mod ast;
pub mod diagnostic;
mod directive;
pub mod expr;
mod format;
mod inline;
mod lint;
mod name;
mod parser;
mod scan;
mod shorthand;
pub mod span;
pub mod value;

pub use crate::{
    ast::SceneAst,
    diagnostic::{Code, Diagnostic, Problem, Severity},
    directive::{directive_usage, duration_ms},
    expr::{Expr, parse_expr},
    format::{
        format_directive, format_duration, format_expr, format_inlines, format_line,
        format_option_text, format_scene, format_speaker,
    },
    inline::{parse_text, parse_text_with},
    lint::{LintConfig, display_width, lint_scene},
    name::{NamePart, fill_name, name_fits, name_parts, name_vars},
    parser::{IMPLICIT_LABEL, ParsedScene, parse_scene, parse_scene_with},
    shorthand::{Shorthand, ShorthandProblem, Shorthands},
    span::{LineIndex, Span, Trivia},
    value::{Value, ValueType},
};
