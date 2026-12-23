use kuroko_script::{LintConfig, Span, ast::BlockKind, display_width, format_scene, lint_scene};

use crate::{parse, problem, valid};

#[test]
fn one_bad_line_does_not_hide_the_others() {
    let source =
        "## start\n\n@shwo rin\n**Rin**: Hi.\n@bg roof wiat\n\nText {oops}.\n\n@jump end\n";
    let parsed = parse(source);
    let lines: Vec<_> = parsed.diagnostics.iter().map(|d| (d.line, d.col)).collect();
    assert_eq!(lines, [(3, 1), (5, 10), (7, 6), (9, 7)]);
    assert!(matches!(
        parsed.ast.labels[0].body[1].kind,
        BlockKind::Dialogue(_)
    ));
}

#[test]
fn diagnostics_carry_file_line_column_and_span() {
    let source = "## start\n\n**凛**: 你好 {oops}\n";
    let parsed = parse(source);
    let diagnostic = &parsed.diagnostics[0];
    let start = source.find("{oops}").unwrap();
    assert_eq!(diagnostic.file, "scenes/test.scene.md");
    assert_eq!((diagnostic.line, diagnostic.col), (3, 11));
    assert_eq!(diagnostic.span, Span::new(start, start + "{oops}".len()));
    let json = serde_json::to_value(diagnostic).unwrap();
    assert_eq!(json["code"], "KRK-E001");
    assert_eq!(json["severity"], "error");
}

#[test]
fn formatting_never_loses_source_that_does_not_parse() {
    let source =
        "## start\n\n@shwo rin at=left\n\n**Rin** Hi there.\n\n@if a = 1\n**Rin**: Kept.\n@endif\n";
    let formatted = format_scene(&parse(source).ast);
    for kept in [
        "@shwo rin at=left",
        "**Rin** Hi there.",
        "@if a = 1",
        "**Rin**: Kept.",
        "@endif",
    ] {
        assert!(
            formatted.contains(kept),
            "{kept} is missing from\n{formatted}"
        );
    }
    assert_eq!(format_scene(&parse(&formatted).ast), formatted);
}

#[test]
fn unclosed_blocks_stop_at_the_next_label() {
    let parsed = parse("## a\n\n@if ok\nText.\n\n## b\n\nText.\n");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert!(parsed.diagnostics[0].message.contains("never closed"));
    assert_eq!(parsed.ast.labels.len(), 2);
}

#[test]
fn stray_control_directives_are_reported() {
    assert!(problem("@endif").contains("without an `@if`"));
    assert!(problem("@if a\nx\n@else\ny\n@else\nz\n@endif").contains("after `@else`"));
    assert!(problem("---\nid: a\n\nText.").contains("never closed by `---`"));
    assert!(problem("---\nid: [a\n---\nText.").contains("invalid frontmatter"));
    assert!(problem("One.\n\n---\n\nTwo.").contains("only fences the frontmatter"));
    assert!(problem("<!-- open\n\nText.").contains("never closed by `-->`"));
}

#[test]
fn speaker_mistakes_are_explained() {
    assert!(problem("**Rin:** Hi.").contains("goes after the closing"));
    assert!(problem("**Rin**：Hi.").contains("ASCII `:`"));
    assert!(problem("**Rin** Hi.").contains("expected `:`"));
    assert!(problem("**Rin**:\n\nHi.").contains("no text"));
    assert!(problem("**Rin** (very shy): Hi.").contains("neither an expression"));
}

#[test]
fn windows_line_endings_and_a_byte_order_mark_are_harmless() {
    let unix = "---\nid: a\n---\n\n## start\n\n**Rin**: One.\nTwo.\n\n<!-- a\nb -->\n@se bell\n";
    let windows = format!("\u{feff}{}", unix.replace('\n', "\r\n"));
    assert_eq!(valid(&windows), valid(unix));
}

#[test]
fn deep_nesting_is_reported() {
    let source = format!("{}x\n{}", "@if a\n".repeat(200), "@endif\n".repeat(200));
    assert!(
        parse(&source)
            .diagnostics
            .iter()
            .any(|d| d.message.contains("nest too deep"))
    );
}

#[test]
fn long_beats_are_linted_by_display_width() {
    let lint = |text: &str, mode: &str| {
        let source = format!("---\ndefault_mode: {mode}\n---\n\n{text}\n");
        let parsed = parse(&source);
        lint_scene("a.scene.md", &source, &parsed.ast, &LintConfig::default())
    };
    assert!(lint(&"字".repeat(128), "adv").is_empty());
    let found = lint(&"字".repeat(129), "adv");
    assert_eq!(found[0].code.as_str(), "KRK-W004");
    assert_eq!(found[0].line, 5);
    assert!(lint(&"字".repeat(129), "nvl").is_empty());
    // Tags take no room.
    assert!(lint(&"{w=0.5}".repeat(200), "adv").is_empty());
    assert_eq!(display_width("abc字。"), 7);
}

/// A comment that is being written, or taken away, goes through every one of
/// these.
#[test]
fn no_text_is_too_broken_to_read() {
    const PIECES: [&str; 14] = [
        "<!--",
        "-->",
        "<!-->",
        "->",
        "-",
        ">",
        "\"",
        "\n",
        "\n\n",
        "@choice\n",
        "- A ",
        "[if: ",
        "{",
        "a",
    ];
    let mut texts = vec![String::new()];
    for _ in 0..4 {
        let longer = texts
            .iter()
            .flat_map(|text| PIECES.map(|piece| format!("{text}{piece}")));
        texts = longer.collect();
        for text in &texts {
            let source = format!("## start\n\n{text}");
            let formatted = format_scene(&parse(&source).ast);
            assert_eq!(format_scene(&parse(&formatted).ast), formatted, "{source}");
        }
    }
}
