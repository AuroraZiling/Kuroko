//! Calls of labels, locals, chance, timed choices and a project's own directives.

use kuroko_script::{
    Shorthand, Shorthands,
    ast::{BlockKind, Choice, ChoiceLimit, Directive, InlineKind},
    format_directive, format_expr, format_inlines, format_scene, parse_scene_with, parse_text,
};

use crate::{blocks, parse};

#[track_caller]
fn directive(source: &str) -> Directive {
    match blocks(source).remove(0).kind {
        BlockKind::Directive(directive) => directive,
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn problem(source: &str) -> String {
    let parsed = parse(source);
    let found: Vec<_> = parsed.diagnostics.iter().map(ToString::to_string).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found.concat()
}

#[test]
fn a_label_is_called_with_arguments_and_gives_something_back() {
    let Directive::CallLabel(call) =
        directive("@call shop#browse(budget=gold / 2, polite=true) -> local.bought")
    else {
        panic!()
    };
    assert_eq!(call.target.to_string(), "shop#browse");
    let args = call.args.iter().map(|(k, v)| (k.as_str(), format_expr(v)));
    let args: Vec<_> = args.collect();
    let budget = ("budget", "gold / 2".to_owned());
    assert_eq!(args, [budget, ("polite", "true".to_owned())]);
    assert_eq!(call.bind.as_deref(), Some("local.bought"));

    let plain = directive("@call #aside()");
    assert_eq!(format_directive(&plain), "@call #aside");
    assert!(!plain.is_beat() && !plain.is_staging());
    let Directive::Return { value: Some(value) } = directive("@return local.price * 2") else {
        panic!()
    };
    assert_eq!(format_expr(&value), "local.price * 2");
    assert!(problem("@call #a b").contains("unexpected text after the call"));
    assert!(problem("@call #").contains("not a valid label id"));
    assert!(problem("@return 1 +").contains("KRK-E001"));
}

#[test]
fn locals_and_chance() {
    let Directive::Local { var, value, .. } = directive("@local count = 3 + 1") else {
        panic!()
    };
    assert_eq!(
        (var.as_str(), format_expr(&value).as_str()),
        ("count", "3 + 1")
    );
    assert!(problem("@local local.count = 3").contains("`@local count = 1`"));
    assert!(problem("@local a.b = 3").contains("a name of one part"));
    assert!(problem("@local a == 3").contains("a single `=`"));

    let Directive::Random { var, low, high, .. } = directive("@random dice.roll=1..max(6, sides)")
    else {
        panic!()
    };
    let ends = (format_expr(&low), format_expr(&high));
    assert_eq!(var, "dice.roll");
    assert_eq!(ends, ("1".to_owned(), "max(6, sides)".to_owned()));
    assert!(problem("@random roll = 6").contains("write both ends"));
    assert!(problem("@random roll = 1..").contains("KRK-E001"));
}

#[test]
fn a_choice_can_be_timed() {
    let limit = |source: &str| match blocks(source).remove(0).kind {
        BlockKind::Choice(Choice { limit, .. }) => limit,
        other => panic!("{other:?}"),
    };
    let options = "\n- Speak -> @set brave = true\n- Say nothing -> @return\n";
    assert_eq!(limit(&format!("@choice{options}")), None);
    assert_eq!(
        limit(&format!("@choice default=2 timeout=2500ms{options}")),
        Some(ChoiceLimit {
            timeout_ms: 2500,
            default: 1
        })
    );
    for (line, expected) in [
        ("timeout=5s", "needs a `default`"),
        ("default=1", "needs a `timeout`"),
        ("timeout=5s default=0", "counted from 1"),
        ("timeout=5s default=3", "there is no option 3"),
        ("timeout=0s default=1", "longer than nothing"),
        ("tiemout=5s", "did you mean `timeout`?"),
        ("now", "unexpected `now`"),
    ] {
        let found = problem(&format!("@choice {line}{options}"));
        assert!(found.contains(expected), "{found}");
    }
}

#[test]
fn text_is_bold_italic_and_set_in_other_fonts() {
    let source = "a {b}bold {i}both{/i}{/b} {font=letter}written{/font} by the \
                  {term:shrine|old shrine}";
    let text = parse_text(source).unwrap();
    assert_eq!(format_inlines(&text), source);
    let InlineKind::Bold(children) = &text[1].kind else {
        panic!()
    };
    assert!(matches!(&children[1].kind, InlineKind::Italic(_)));
    let broken = |text: &str| parse_text(text).unwrap_err()[0].message.clone();
    assert!(broken("{font}a{/font}").contains("the name of a font"));
    assert!(broken("{b}a{/i}").contains("expected `{/b}`"));
    assert!(broken("{term:shrine}").contains("{term:<entry>|<words>}"));
}

fn heartbeat() -> Shorthands {
    let mut known = Shorthands::default();
    let lines = [
        "@se heartbeat volume={strength}",
        "@camera shake={strength}(0.3s)",
        "@bg {place}_{{weather}} {words}",
    ];
    let params = [
        ("strength", Some("0.5")),
        ("place", None),
        ("words", Some("\"a, b\"")),
    ];
    let params = params.map(|(name, value)| (name.to_owned(), value.map(str::to_owned)));
    let shorthand = Shorthand {
        description: String::new(),
        params: params.into(),
        lines: lines.map(str::to_owned).into(),
    };
    known.insert("heartbeat", shorthand);
    known
}

#[test]
fn a_project_has_directives_of_its_own() {
    let known = heartbeat();
    let source = "@heartbeat place=roof words=\"Up on the roof\"\n";
    let parsed = parse_scene_with("a", source, &known);
    assert_eq!(parsed.diagnostics, []);
    assert_eq!(format_scene(&parsed.ast), source);
    let BlockKind::Directive(directive) = &parsed.ast.labels[0].body[0].kind else {
        panic!()
    };
    assert!(directive.is_staging() && directive.name() == "heartbeat");
    let parts: Vec<_> = directive.parts().iter().map(format_directive).collect();
    assert_eq!(
        parts,
        [
            "@se heartbeat volume=0.5",
            "@camera shake=0.5(0.3s)",
            "@bg roof_{{weather}} \"Up on the roof\"",
        ]
    );

    for (source, expected) in [
        ("@heartbeat", "needs `place`"),
        ("@heartbeat place=a strenght=1", "did you mean `strength`?"),
        (
            "@heartbeat place=a strength=7",
            "in `@heartbeat`: `volume` is between 0 and 1",
        ),
        ("@heartbeat place=a place=b", "given twice"),
        ("@heartbeat roof", "written `name=value`"),
        ("@heartbaet place=a", "did you mean `@heartbeat`?"),
    ] {
        let parsed = parse_scene_with("a", source, &known);
        let found = parsed.diagnostics[0].to_string();
        assert!(found.contains(expected), "{found}");
    }
    let cue = "A{do: @heartbeat place=roof}b.\n";
    let parsed = parse_scene_with("a", cue, &known);
    assert_eq!(parsed.diagnostics, []);
    assert_eq!(format_scene(&parsed.ast), cue);
}

#[test]
fn definitions_are_looked_at() {
    let problems = |name: &str, line: &str| -> Vec<String> {
        let shorthand = Shorthand {
            params: [("a".to_owned(), Some("2".to_owned()))].into(),
            lines: vec![line.to_owned()],
            ..Shorthand::default()
        };
        let found = shorthand.problems(name).into_iter();
        found.map(|problem| problem.message).collect()
    };
    assert_eq!(problems("pulse", "@fx blur intensity=0.{a}"), [""; 0]);
    for (name, line, expected) in [
        ("wait", "@fx blur", "every game has"),
        ("a-b", "@fx blur", "not a valid name"),
        ("pulse", "@pulse", "not a directive every game has"),
        ("pulse", "fx blur", "expected a directive"),
        ("pulse", "@fx blur intensity={a}", "between 0 and 1"),
        ("pulse", "@fx blur intensity={b}", "no parameter `b`"),
        ("pulse", "@if true", "on a line of its own"),
    ] {
        let found = problems(name, line);
        assert!(found.len() == 1 && found[0].contains(expected), "{found:?}");
    }
    for (name, shorthand) in heartbeat().iter() {
        assert_eq!(shorthand.problems(name), []);
        let usage = "@heartbeat place=<value> [strength=0.5] [words=\"a, b\"]";
        assert_eq!(shorthand.usage(name), usage);
    }
}
