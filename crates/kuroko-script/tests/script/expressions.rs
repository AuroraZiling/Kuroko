use kuroko_script::{
    Value, ValueType,
    expr::{evaluate, infer_type},
    format_expr, parse_expr,
};

fn lookup(path: &str) -> Option<Value> {
    Some(match path {
        "n" => Value::Int(7),
        "x" => Value::Float(0.5),
        "ok" => Value::Bool(true),
        "player.name" => Value::String("由真".into()),
        "items" => Value::List(vec![Value::String("key".into()), Value::Int(3)]),
        _ => return None,
    })
}

#[track_caller]
fn eval(source: &str) -> Value {
    let expr = parse_expr(source, 0).unwrap_or_else(|e| panic!("{source}: {e}"));
    let value = evaluate(&expr, &lookup).unwrap_or_else(|e| panic!("{source}: {e}"));
    let inferred = infer_type(&expr, &|path| lookup(path).map(|v| v.value_type()));
    assert_eq!(inferred, Ok(value.value_type()), "{source}");
    let formatted = format_expr(&expr);
    assert_eq!(
        parse_expr(&formatted, 0).unwrap(),
        expr,
        "{source} -> {formatted}"
    );
    value
}

#[track_caller]
fn eval_error(source: &str) -> String {
    evaluate(&parse_expr(source, 0).unwrap(), &lookup)
        .unwrap_err()
        .message
}

#[track_caller]
fn type_error(source: &str) -> String {
    let expr = parse_expr(source, 0).unwrap();
    infer_type(&expr, &|path| lookup(path).map(|v| v.value_type()))
        .unwrap_err()
        .message
}

#[track_caller]
fn syntax_error(source: &str) -> (String, usize) {
    let error = parse_expr(source, 0).unwrap_err();
    (error.message, error.span.start)
}

#[test]
fn multiplication_binds_tighter_than_addition() {
    assert_eq!(eval("1 + 2 * 3"), Value::Int(7));
    assert_eq!(eval("(1 + 2) * 3"), Value::Int(9));
}

#[test]
fn operators_are_left_associative() {
    assert_eq!(eval("10 - 4 - 3"), Value::Int(3));
    assert_eq!(eval("10 - (4 - 3)"), Value::Int(9));
    assert_eq!(eval("100 / 10 / 2"), Value::Int(5));
}

#[test]
fn comparison_binds_tighter_than_logic() {
    assert_eq!(eval("1 < 2 && 3 >= 3 || false"), Value::Bool(true));
    assert_eq!(eval("false && true || true"), Value::Bool(true));
    assert_eq!(eval("false && (true || true)"), Value::Bool(false));
    assert_eq!(eval("1 + 1 == 2"), Value::Bool(true));
}

#[test]
fn prefix_operators_stack_and_bind_tightest() {
    assert_eq!(eval("!!ok"), Value::Bool(true));
    assert_eq!(eval("-n + 10"), Value::Int(3));
    assert_eq!(eval("3 - -2"), Value::Int(5));
    assert_eq!(eval("!(n == 7)"), Value::Bool(false));
}

#[test]
fn ints_stay_ints_and_floats_are_contagious() {
    assert_eq!(eval("7 / 2"), Value::Int(3));
    assert_eq!(eval("-7 % 4"), Value::Int(-3));
    assert_eq!(eval("n * x"), Value::Float(3.5));
    assert_eq!(eval("7 / 2.0"), Value::Float(3.5));
    assert_eq!(eval("n == 7.0"), Value::Bool(true));
}

#[test]
fn strings_and_lists_join() {
    assert_eq!(eval(r#""a" + "b""#), Value::String("ab".into()));
    assert_eq!(eval(r#"len(items + "map")"#), Value::Int(3));
    assert_eq!(eval(r#"items - "key" == [3]"#), Value::Bool(true));
    assert_eq!(eval("[1, 2] + [3] == [1, 2, 3]"), Value::Bool(true));
}

#[test]
fn builtins_compute() {
    assert_eq!(eval(r#"contains(items, "key")"#), Value::Bool(true));
    assert_eq!(eval("contains(items, 4)"), Value::Bool(false));
    assert_eq!(eval("len(player.name)"), Value::Int(2));
    assert_eq!(eval("min(3, 1, 2)"), Value::Int(1));
    assert_eq!(eval("max(1, 2.5)"), Value::Float(2.5));
    assert_eq!(eval("max(3, 2.5)"), Value::Float(3.0));
    assert_eq!(eval("clamp(n, 0, 5)"), Value::Int(5));
}

#[test]
fn logic_short_circuits() {
    assert_eq!(eval("false && 1 / 0 == 1"), Value::Bool(false));
    assert_eq!(eval("true || 1 / 0 == 1"), Value::Bool(true));
}

#[test]
fn evaluation_never_panics_or_produces_non_finite_numbers() {
    assert_eq!(eval_error("1 / 0"), "division by zero");
    assert_eq!(eval_error("1 % 0"), "division by zero");
    assert_eq!(eval_error("1.0 / 0"), "division by zero");
    assert_eq!(
        eval_error("9223372036854775807 + 1"),
        "the result is out of range"
    );
    assert_eq!(
        eval_error("(-9223372036854775807 - 1) / -1"),
        "the result is out of range"
    );
    assert_eq!(eval_error("missing + 1"), "undeclared variable `missing`");
}

#[test]
fn types_are_checked_before_running() {
    assert_eq!(
        type_error(r#"n + "a""#),
        "`+` does not apply to int and string"
    );
    assert_eq!(type_error("n && ok"), "`&&` does not apply to int and bool");
    assert_eq!(type_error("!n"), "`!` expects a bool, found int");
    assert_eq!(type_error("ok < ok"), "`<` does not apply to bool and bool");
    assert_eq!(
        type_error("len(n)"),
        "`len` expects a list or a string, found int"
    );
    assert_eq!(type_error("missing"), "undeclared variable `missing`");
    let expr = parse_expr("x + 1", 0).unwrap();
    assert_eq!(
        infer_type(&expr, &|_| Some(ValueType::Float)),
        Ok(ValueType::Float)
    );
}

#[test]
fn syntax_errors_point_at_the_offending_character() {
    assert_eq!(syntax_error("a = 1").1, 2);
    assert!(syntax_error("a = 1").0.contains("write `==`"));
    assert_eq!(syntax_error("(1 + 2"), ("missing `)`".to_owned(), 0));
    assert_eq!(
        syntax_error("1 +"),
        ("the expression ends too early".to_owned(), 3)
    );
    assert!(
        syntax_error("contian(items, 1)")
            .0
            .contains("unknown function")
    );
    assert!(syntax_error("len()").0.contains("expected `len(value)`"));
    assert!(syntax_error("'a'").0.contains("double quotes"));
    assert!(
        syntax_error("99999999999999999999")
            .0
            .contains("out of range")
    );
    assert!(syntax_error("a.").0.contains("after `.`"));
}

#[test]
fn hostile_nesting_is_an_error_not_a_stack_overflow() {
    assert!(syntax_error(&"(".repeat(100_000)).0.contains("too complex"));
    assert!(syntax_error(&"!".repeat(100_000)).0.contains("too complex"));
    assert!(
        syntax_error(&"1+".repeat(100_000))
            .0
            .contains("too complex")
    );
}
