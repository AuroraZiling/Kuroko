use kuroko_script::ast::{BlockKind, Inline, InlineKind};

use crate::{blocks, problem};

#[track_caller]
fn inlines(source: &str) -> Vec<InlineKind> {
    match blocks(source).remove(0).kind {
        BlockKind::Narration(text) => kinds(&text),
        BlockKind::Dialogue(dialogue) => kinds(&dialogue.text),
        other => panic!("{other:?}"),
    }
}

fn kinds(inlines: &[Inline]) -> Vec<InlineKind> {
    inlines.iter().map(|inline| inline.kind.clone()).collect()
}

fn text(text: &str) -> InlineKind {
    InlineKind::Text(text.to_owned())
}

#[test]
fn pacing_tags() {
    assert_eq!(
        inlines("Wait{w} and{w=0.5} go{w=250ms}.{nw}"),
        [
            text("Wait"),
            InlineKind::Pause(None),
            text(" and"),
            InlineKind::Pause(Some(500)),
            text(" go"),
            InlineKind::Pause(Some(250)),
            text("."),
            InlineKind::NoWait,
        ]
    );
}

#[test]
fn spans_nest() {
    let found = inlines("a {shake}b {color=#ff0000}c{/color}{/shake} {wave}d{/wave}");
    let InlineKind::Shake(children) = &found[1] else {
        panic!("{found:?}")
    };
    let InlineKind::Color(color, inner) = &children[1].kind else {
        panic!("{children:?}")
    };
    assert_eq!((color.as_str(), kinds(inner)), ("#ff0000", vec![text("c")]));
    assert!(matches!(&found[3], InlineKind::Wave(_)));
}

#[test]
fn speed_and_size_take_factors() {
    let found = inlines("{speed=0.5}slow{/speed}{size=1.2}big{/size}");
    assert!(matches!(&found[0], InlineKind::Speed(f, _) if *f == 0.5));
    assert!(matches!(&found[1], InlineKind::Size(f, _) if *f == 1.2));
    assert!(problem("{speed=fast}x{/speed}").contains("takes a factor"));
}

#[test]
fn ruby_and_variables() {
    assert_eq!(
        inlines("{ruby:約束|やくそく}, {{player.name}}!"),
        [
            InlineKind::Ruby {
                base: "約束".into(),
                text: "やくそく".into()
            },
            text(", "),
            InlineKind::Var("player.name".into()),
            text("!"),
        ]
    );
    assert!(problem("{{a + 1}}").contains("compute with `@set` first"));
}

#[test]
fn cues_hold_staging_directives() {
    let found = inlines("**Rin**: You {do: @se slap; @show rin/shocked}idiot!");
    let InlineKind::Do(actions) = &found[1] else {
        panic!("{found:?}")
    };
    let names: Vec<_> = actions
        .iter()
        .map(|action| action.directive.name())
        .collect();
    assert_eq!(names, ["se", "show"]);
    assert!(problem("a {do: @jump #x} b").contains("cannot run in the middle of a line"));
    assert!(problem("a {do: @bg x wait} {do: @wait 1s}").contains("`@wait` cannot run"));
    // A string in a cue may hold the characters that end it.
    let found = inlines(r#"a {do: @bg x "a } b; c"} b"#);
    assert!(matches!(&found[1], InlineKind::Do(actions) if actions.len() == 1));
}

#[test]
fn backslashes_make_markup_literal() {
    assert_eq!(
        inlines(r"\@home is \{here\} \\ \<!-- x"),
        [text(r"@home is {here} \ <!-- x")]
    );
    assert_eq!(inlines(r"\## not a label"), [text("## not a label")]);
    assert_eq!(inlines(r"\**not a speaker**"), [text("**not a speaker**")]);
    assert_eq!(inlines(r"C:\path"), [text(r"C:\path")]);
}

#[test]
fn inline_comments_are_kept_apart_from_text() {
    assert_eq!(
        inlines("before <!-- todo --> after"),
        [
            text("before "),
            InlineKind::Comment("todo".into()),
            text(" after")
        ]
    );
}

#[test]
fn lines_of_a_paragraph_are_joined_by_breaks_and_tags_may_span_them() {
    assert_eq!(inlines("one\n  two"), [text("one\ntwo")]);
    let found = inlines("{shake}one\ntwo{/shake}");
    assert!(matches!(&found[0], InlineKind::Shake(c) if kinds(c) == [text("one\ntwo")]));
}

#[test]
fn malformed_tags_are_reported() {
    assert!(problem("{shake}a").contains("never closed with `{/shake}`"));
    assert!(problem("a{/wave}").contains("closes nothing"));
    assert!(problem("{shake}{wave}a{/shake}{/wave}{/shake}").contains("expected `{/wave}`"));
    assert!(problem("{blink}a").contains("unknown inline tag `{blink}`"));
    assert!(problem("{color=red}a{/color}").contains("such as `#ec4899`"));
    assert!(problem("a {w").contains("`{` is never closed"));
}

#[test]
fn a_text_outside_of_a_script_has_the_same_tags() {
    let said = kuroko_script::parse_text("Wait{w}\n{shake}now{/shake}").expect("a text");
    assert_eq!(
        said.iter()
            .map(|inline| inline.span.start)
            .collect::<Vec<_>>(),
        [0, 4, 8, 8],
        "places count from the start of the text"
    );
    assert!(matches!(said[3].kind, InlineKind::Shake(_)), "{said:?}");
    let problems = kuroko_script::parse_text("One\n{shake}two").expect_err("not closed");
    assert_eq!((problems.len(), problems[0].span.start), (1, 4));
}
