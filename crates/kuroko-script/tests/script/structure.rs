use kuroko_script::{
    ast::{BlockKind, DialogueMode, Directive},
    format_expr, format_inlines,
};

use crate::{blocks, problem, valid};

#[test]
fn frontmatter_is_typed_and_kept_verbatim() {
    let ast = valid(
        "---\nid: ch01_rooftop\ntitle: \"Sunset: Rooftop\" # shown in saves\ndefault_mode: nvl\nmood: calm\n---\n\nText.\n",
    );
    let frontmatter = ast.frontmatter.unwrap();
    assert_eq!(frontmatter.id.as_deref(), Some("ch01_rooftop"));
    assert_eq!(frontmatter.title.as_deref(), Some("Sunset: Rooftop"));
    assert_eq!(frontmatter.default_mode, Some(DialogueMode::Nvl));
    assert!(frontmatter.raw.contains("# shown in saves") && frontmatter.raw.contains("mood: calm"));
}

#[test]
fn content_before_a_heading_belongs_to_start() {
    let ast = valid("Hello.\n\n## next | The Next Part\n\nBye.\n");
    let labels: Vec<_> = ast
        .labels
        .iter()
        .map(|l| (l.id.as_str(), l.title.as_deref(), l.implicit))
        .collect();
    assert_eq!(
        labels,
        [
            ("start", None, true),
            ("next", Some("The Next Part"), false)
        ]
    );
}

#[test]
fn comments_alone_do_not_imply_a_start_label() {
    let ast = valid("<!-- Draft two. -->\n\n## start\n\nHello.\n");
    assert_eq!(ast.preamble.len(), 1);
    assert_eq!(ast.labels.len(), 1);
}

#[test]
fn dialogue_header_forms() {
    let read = |source: &str| match blocks(source).remove(0).kind {
        BlockKind::Dialogue(d) => (
            d.speaker,
            d.display_as,
            d.expression,
            d.voice,
            format_inlines(&d.text),
        ),
        other => panic!("{other:?}"),
    };
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(
        read("**Rin**: Hi."),
        ("Rin".into(), None, None, None, "Hi.".into())
    );
    assert_eq!(
        read("**rin** as \"???\" (shy, voice=rin/001): Hi."),
        (
            "rin".into(),
            some("???"),
            some("shy"),
            some("rin/001"),
            "Hi.".into()
        )
    );
    assert_eq!(
        read("**Rin** (voice=a): x"),
        ("Rin".into(), None, None, some("a"), "x".into())
    );
    assert_eq!(
        read("**Old Man**:\nFirst line.\nSecond line."),
        (
            "Old Man".into(),
            None,
            None,
            None,
            "First line.\nSecond line.".into()
        )
    );
}

#[test]
fn paragraphs_end_at_blank_lines_and_markup() {
    let kinds: Vec<_> =
        blocks("One.\nStill one.\n\nTwo.\n@se bell\n**Rin**: Three.\n**Sora**: Four.")
            .iter()
            .map(|block| match &block.kind {
                BlockKind::Narration(_) => "narration",
                BlockKind::Dialogue(_) => "dialogue",
                BlockKind::Directive(_) => "directive",
                other => panic!("{other:?}"),
            })
            .collect();
    assert_eq!(
        kinds,
        [
            "narration",
            "narration",
            "directive",
            "dialogue",
            "dialogue"
        ]
    );
}

#[test]
fn frozen_ids_attach_to_the_next_beat() {
    let blocks = blocks(
        "<!-- @id ch01_001 -->\n**Rin**: Hi.\n\n<!-- a note -->\n\n<!-- @id ch01_002 -->\n@choice\n- Go -> @jump #x\n",
    );
    assert_eq!(blocks[0].id.as_ref().unwrap().id, "ch01_001");
    assert!(matches!(&blocks[1].kind, BlockKind::Comment(text) if text == "a note"));
    assert_eq!(blocks[2].id.as_ref().unwrap().id, "ch01_002");
}

#[test]
fn a_frozen_id_before_anything_else_dangles() {
    assert!(problem("<!-- @id a -->\n@se bell\n\nText.").contains("precedes no beat"));
    assert!(problem("Text.\n\n<!-- @id a -->\n").contains("precedes no beat"));
    assert!(problem("<!-- @id two words -->\nText.").contains("`<!-- @id ch01_001 -->`"));
}

#[test]
fn conditions_nest() {
    let blocks = blocks(
        "@if affection.rin >= 3\n**Rin**: Hi.\n@if has_letter\n@se paper\n@endif\n@elif affection.rin > 0\nHm.\n@else <!-- cold -->\n@jump #bad\n@endif\n",
    );
    let BlockKind::If(block) = &blocks[0].kind else {
        panic!()
    };
    let conditions: Vec<_> = block
        .branches
        .iter()
        .map(|b| b.condition.as_ref().map(format_expr))
        .collect();
    assert_eq!(
        conditions,
        [
            Some("affection.rin >= 3".to_owned()),
            Some("affection.rin > 0".to_owned()),
            None
        ]
    );
    assert!(matches!(&block.branches[0].body[1].kind, BlockKind::If(_)));
    assert_eq!(block.branches[2].trailing_comment.as_deref(), Some("cold"));
}

#[test]
fn choices_read_conditions_hints_and_actions() {
    let blocks = blocks(concat!(
        "@choice\n",
        "- Give her the {color=#ec4899}letter{/color} [if: has_letter && len(items) > 0] -> ",
        "@set affection.rin += 2; @jump #confess\n",
        "\n",
        "<!-- needs courage -->\n",
        "- Say it, {{player.name}} [disabled_if: contains(items, \"doubt\"), hint: \"Not, now\"] ->\n",
        "- Ask -> @call logic:roll_check(dc=12) -> ok\n",
        "\n",
        "After the menu.\n",
    ));
    let BlockKind::Choice(choice) = &blocks[0].kind else {
        panic!()
    };
    assert_eq!(choice.options.len(), 3);
    let first = &choice.options[0];
    assert_eq!(
        first.condition.as_ref().map(format_expr).unwrap(),
        "has_letter && len(items) > 0"
    );
    assert_eq!(first.actions.len(), 2);
    let second = &choice.options[1];
    let disabled = second.disabled_if.as_ref().unwrap();
    assert_eq!(
        format_expr(&disabled.condition),
        "contains(items, \"doubt\")"
    );
    assert_eq!(disabled.hint.as_deref(), Some("Not, now"));
    assert_eq!(second.leading_comments, ["needs courage"]);
    assert!(second.actions.is_empty());
    assert!(
        matches!(&choice.options[2].actions[0].directive, Directive::Call(c) if c.bind.is_some())
    );
    assert!(matches!(&blocks[1].kind, BlockKind::Narration(_)));
}

#[test]
fn choice_mistakes_are_explained() {
    assert!(problem("@choice\n\nText.").contains("has no options"));
    assert!(problem("@choice\n- Go home").contains("the option has no `->`"));
    assert!(problem("@choice\n- Go -> #home").contains("expected a directive"));
    assert!(problem("@choice\n- Go -> @bg roof").contains("cannot be an option's action"));
    assert!(problem("@choice\n- Go -> @jump #a; @set x = 1").contains("nothing runs after"));
    assert!(problem("@choice\n- Go [if: a = 1] -> @jump #a").contains("write `==`"));
}

#[test]
fn labels_must_be_ids_and_unique() {
    assert!(problem("## Two Words\n\nText.").contains("`## some_id | Two Words`"));
    assert!(problem("## a\n\nText.\n\n## a\n\nText.").contains("duplicate label `a`"));
    assert!(problem("Text.\n\n## start\n\nText.").contains("duplicate label `start`"));
    assert!(problem("# Title\n\nText.").contains("only `## label` headings"));
}

#[test]
fn a_comment_can_be_empty() {
    // As in Markdown: https://spec.commonmark.org/0.31.2/#html-comment
    for empty in ["<!-->", "<!--->", "<!---->", "<!-- -->"] {
        let comment = BlockKind::Comment(String::new());
        assert_eq!(blocks(&format!("## start\n\n{empty}\n"))[0].kind, comment);

        let source = format!(
            "## start\n\n@bg hill {empty}\n\n@choice\n{empty}\n- Go {empty} -> @jump #start {empty}\n"
        );
        let blocks = blocks(&source);
        assert_eq!(blocks[0].trailing_comment.as_deref(), Some(""), "{source}");
        let BlockKind::Choice(choice) = &blocks[1].kind else {
            panic!("{source}")
        };
        assert_eq!(choice.options[0].leading_comments, [""]);
        assert_eq!(choice.options[0].trailing_comment.as_deref(), Some(""));
    }
}

#[test]
fn a_quotation_mark_in_a_label_is_only_text() {
    let source = "## start\n\n@choice\n- He is 6\" tall [if: tall] -> @jump #start <!-- a \" b -->\n- \"Hi\" <!-- x -> y --> -> @set a = \"<!-- c -->\" <!-- d -->\n";
    let BlockKind::Choice(choice) = &blocks(source)[0].kind else {
        panic!("a menu")
    };
    let [tall, hi] = &choice.options[..] else {
        panic!("two options")
    };
    assert_eq!(format_inlines(&tall.label), "He is 6\" tall");
    assert_eq!(tall.trailing_comment.as_deref(), Some("a \" b"));
    assert_eq!(format_inlines(&hi.label), "\"Hi\" <!-- x -> y -->");
    assert_eq!(hi.actions.len(), 1);
    assert_eq!(hi.trailing_comment.as_deref(), Some("d"));

    let missing = problem("## start\n\n@choice\n- Go \"on <!-- note -->\n");
    assert!(missing.contains("the option has no `->`"), "{missing}");
}
