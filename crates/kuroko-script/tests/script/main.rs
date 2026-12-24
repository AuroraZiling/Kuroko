//! Tests of the `.scene.md` language through the crate's public API.

mod directives;
mod expressions;
mod formatting;
mod inline;
mod recovery;
mod stories;
mod structure;

use kuroko_script::{
    ParsedScene, SceneAst,
    ast::{Block, BlockKind, Directive},
    format_scene, parse_scene,
};

fn parse(source: &str) -> ParsedScene {
    parse_scene("scenes/test.scene.md", source)
}

/// Parses `source`, which must be valid, and checks that formatting it keeps
/// its meaning and is stable.
#[track_caller]
fn valid(source: &str) -> SceneAst {
    let parsed = parse(source);
    assert_eq!(parsed.diagnostics, [], "{source}");
    let formatted = format_scene(&parsed.ast);
    let again = parse(&formatted);
    assert_eq!(again.diagnostics, [], "formatted:\n{formatted}");
    assert_eq!(again.ast, parsed.ast, "formatted:\n{formatted}");
    assert_eq!(format_scene(&again.ast), formatted);
    parsed.ast
}

/// The blocks of the only label of a valid scene.
#[track_caller]
fn blocks(source: &str) -> Vec<Block> {
    let mut ast = valid(source);
    assert_eq!(ast.labels.len(), 1, "{source}");
    ast.labels.remove(0).body
}

#[track_caller]
fn directive(source: &str) -> Directive {
    match blocks(source).remove(0).kind {
        BlockKind::Directive(directive) => directive,
        other => panic!("{source} parsed as {other:?}"),
    }
}

/// The message, help included, of the only problem in `source`.
#[track_caller]
fn problem(source: &str) -> String {
    let parsed = parse(source);
    assert_eq!(
        parsed.diagnostics.len(),
        1,
        "{source}\n{:#?}",
        parsed.diagnostics
    );
    let diagnostic = &parsed.diagnostics[0];
    assert_eq!(diagnostic.code.as_str(), "KRK-E001");
    format!(
        "{} | {}",
        diagnostic.message,
        diagnostic.help.as_deref().unwrap_or_default()
    )
}
