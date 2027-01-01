use meloc_core::{EvalContext, RuntimeValue, evaluate_formula};
use std::collections::BTreeMap;

fn ctx() -> EvalContext {
    EvalContext::new(BTreeMap::new(), BTreeMap::new())
}

fn eval_text(expr: &str) -> String {
    evaluate_formula(expr, &ctx()).unwrap().to_text()
}

fn eval_value(expr: &str) -> RuntimeValue {
    evaluate_formula(expr, &ctx()).unwrap()
}

fn assert_valid(expr: &str, expected: &str) {
    assert_eq!(eval_text(expr), expected, "expr: {expr}");
}

fn assert_invalid(expr: &str) {
    assert!(
        evaluate_formula(expr, &ctx()).is_err(),
        "expr should fail: {expr}"
    );
}

#[test]
fn new_native_properties_and_functions() {
    let cases = [
        ("5.clamp(1, 3)", "3"),
        ("5.clamp(min: 1, max: 3)", "3"),
        ("-1.clamp(1, 3)", "1"),
        ("2.clamp(1, 3)", "2"),
        ("\"banana\".replace(\"a\", \"o\")", "bonono"),
        (
            "\"banana\".replace(occurrence: \"a\", replacement: \"o\")",
            "bonono",
        ),
        ("\"Hello\".lowercase", "hello"),
        ("\"Hello\".uppercase", "HELLO"),
        ("list(1, 2, 3).reverse", "list(3, 2, 1)"),
        ("list(\"a\", \"b\").reverse", "list(b, a)"),
        ("list(1, 2, 3).replace(2, 9)", "list(1, 9, 3)"),
        (
            "list(1, 2, 3).replace(occurrence: 2, replacement: 9)",
            "list(1, 9, 3)",
        ),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("5.clamp(3, 1)");
    assert_invalid("list(1, 2).replace(\"x\", 9)");
    assert_invalid("list(1, 2).replace(1, \"x\")");
}

#[test]
fn number_root() {
    let cases = [
        ("9.root(2)", "3"),
        ("9.root(degree: 2)", "3"),
        ("27.root(3)", "3"),
        ("16.root(4)", "2"),
        ("-8.root(3)", "-2"),
        ("1.root(2)", "1"),
        ("0.root(3)", "0"),
        ("0.25.root(2)", "0.5"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("8.root(2)");
    assert_invalid("-9.root(2)");
    assert_invalid("9.root(0)");
    assert_invalid("9.root(-2)");
}

#[test]
fn assertion_native_properties() {
    let cases = [("yes.as-text", "yes"), ("no.as-text", "no")];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
}

#[test]
fn number_native_properties_and_functions() {
    let cases = [
        ("(-8.75).absolute", "8.75"),
        ("8.75.round", "9"),
        ("8.75.round-down", "8"),
        ("8.75.round-up", "9"),
        ("8.75.as-text", "8.75"),
        ("2.is-even", "yes"),
        ("3.is-even", "no"),
        ("2.is-odd", "no"),
        ("3.is-odd", "yes"),
        ("5.add(3)", "8"),
        ("5.add(number: 3)", "8"),
        ("5.add(number: 3)", "8"),
        ("5.subtract(3)", "2"),
        ("5.multiply(3)", "15"),
        ("6.divide(3)", "2"),
        ("6.divide(by: 3)", "2"),
        ("6.divide(by: 3)", "2"),
        ("7.modulo(3)", "1"),
        ("7.modulo(by: 3)", "1"),
        ("7.modulo(by: 3)", "1"),
        ("2.power(3)", "8"),
        ("2.power(of: 3)", "8"),
        ("8.755.round-to(2)", "8.76"),
        ("8.755.round-to(decimal-places: 2)", "8.76"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("5.add(\"3\")");
    assert_invalid("5.divide(0)");
    assert_invalid("5.add(3, number: 4)");
}

#[test]
fn text_native_properties_and_functions() {
    let cases = [
        ("\"hello\".count", "5"),
        ("\" hi \".trimmed", "hi"),
        (
            "\"   hola       que tal?    \".spaces-collapsed",
            " hola que tal? ",
        ),
        ("\"   \".spaces-collapsed", " "),
        ("\"hola\".capitalized", "Hola"),
        ("\"hOLA\".capitalized", "HOLA"),
        ("\"hi\".as-list", "list(h, i)"),
        ("\"hi\".as-text", "hi"),
        ("\"5\".as-number", "5"),
        ("\"-8.75\".as-number", "-8.75"),
        ("\"yes\".as-assertion", "yes"),
        ("\"no\".as-assertion", "no"),
        ("\"hello\".contains(\"ell\")", "yes"),
        ("\"hello\".contains(\"x\")", "no"),
        ("\"hello\".ends-with(\"lo\")", "yes"),
        ("\"hello\".starts-with(\"he\")", "yes"),
        ("\"a\".add(\"b\")", "ab"),
        ("\"a\".add(text: \"b\")", "ab"),
        ("\"hello\".replace(\"l\", \"L\", 1)", "heLlo"),
        (
            "\"hello\".replace(occurrence: \"l\", replacement: \"L\", count: 1)",
            "heLlo",
        ),
        ("\"a,b\".split(\",\")", "list(a, b)"),
        ("\"a,b\".split(by: \",\")", "list(a, b)"),
        ("\"a,b\".split(by: \",\")", "list(a, b)"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_valid("\"abc\".as-number", "none");
    assert_valid("\"5x\".as-number", "none");
    assert_valid("\"true\".as-assertion", "none");
    assert_valid("\"1\".as-assertion", "none");
    assert_valid("\"YES\".as-assertion", "none");
    assert_invalid("\"some\".as-presence");
    assert_invalid("\"a\".add(1)");
    assert_invalid("\"a\".add(\"b\", text: \"c\")");
}

#[test]
fn list_native_properties_and_functions() {
    let cases = [
        ("list(1, 2, 3).count", "3"),
        ("list(1, 2, 3).count-filtered(it.is-odd)", "2"),
        ("list(1, 2, 3).count-filtered(it > 5)", "0"),
        ("list(1, 2).as-text", "12"),
        ("list(1, 2).join-as-text(\", \")", "1, 2"),
        ("list(1, 2).add(3)", "list(1, 2, 3)"),
        ("list(1, 2).add(item: 3)", "list(1, 2, 3)"),
        ("list(1, 2).set(1, 9)", "list(9, 2)"),
        ("list(1, 2).set(index: 1, value: 9)", "list(9, 2)"),
        ("list(1, 2).get(1)", "1"),
        ("list(1, 2).get(index: 2)", "2"),
        ("list(1, 2, 3, 4).filter(it.is-even)", "list(2, 4)"),
        ("list(1, 2, 3).transform(it.as-text)", "list(1, 2, 3)"),
        ("list(1, 2).every(it = some)", "yes"),
        ("list(1, 2).every(it > 1)", "no"),
        ("list(1, 2).at-least-one(it > 1)", "yes"),
        ("list(1, 2).at-least-one(it > 2)", "no"),
        // the first item that decides the result is the last one checked
        ("list(1, 0).every(1.divide(it) > 1)", "no"),
        ("list(1, 0).at-least-one(1.divide(it) = 1)", "yes"),
        ("repeated-list(\"x\", 2)", "list(x, x)"),
        ("repeated-list(value: none, count: 2)", "list(none, none)"),
        ("list(1, 2).join(list(3, 4))", "list(1, 2, 3, 4)"),
        ("list(1, 2).join(list: list(3))", "list(1, 2, 3)"),
        ("list(\"a\", \"b\").join-as-text(\", \")", "a, b"),
        ("list(\"a\", \"b\").join-as-text(separator: \"|\")", "a|b"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("list(1, 2).add(\"3\")");
    assert_invalid("list(1, 2).set(1, \"x\")");
    assert_valid("list(1, 2).join-as-text(\",\")", "1,2");
    assert_invalid("list(1, 2).join-as-text(1)");
    assert_invalid("list(1, 2).at-least-one(it)");
    assert_invalid("list(1, 2).at-least-one()");
    assert_invalid("list(1, 0).every(1.divide(it) = 1)");
    assert_invalid("list(1, 0).at-least-one(1.divide(it) > 1)");
    assert_invalid("list(1, \"1\")");
}

#[test]
fn none_and_some_native_properties() {
    assert_invalid("none.as-text");
    assert_invalid("some.as-text");
    assert_eq!(eval_value("none"), RuntimeValue::None);
    // `some` can be used in a formula (presence check) but not as concrete output
    assert_valid("5 = some", "yes");
    assert_valid("none = some", "no");
    assert_eq!(eval_value("some"), RuntimeValue::Some); // raw eval returns keyword; output/default type checks reject it
}

#[test]
fn operators_and_logic() {
    let cases = [
        ("yes and no", "no"),
        ("yes or no", "yes"),
        ("not no", "yes"),
        ("not yes", "no"),
        ("5 = 5.00", "yes"),
        ("\"hello\" != \"hello\"", "no"),
        ("1 != 2", "yes"),
        ("1 != 1", "no"),
        ("yes != no", "yes"),
        ("none != none", "no"),
        ("no = some", "yes"),
        ("\"yes\" = yes", "no"),
        ("1 < 2", "yes"),
        ("2 <= 2", "yes"),
        ("3 > 2", "yes"),
        ("3 >= 4", "no"),
        ("if yes then \"a\" else \"b\"", "a"),
        ("if no then \"a\" else \"b\"", "b"),
        (r#""x{if no then \"a\" else \"b\"}y""#, "xby"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("if yes then yes");
}

#[test]
fn named_and_positional_arguments_cannot_be_mixed() {
    assert_invalid("\"a\".add(\"b\", text: \"c\")");
    assert_invalid("5.add(3, number: 4)");
    assert_invalid("list(1, 2).set(1, 9, value: 10)");
}

#[test]
fn hyphen_arguments_are_rejected() {
    assert_invalid("5.add(-number 3)");
    assert_invalid("5.add(-number)");
    assert_valid("5.add(-3)", "2");
    assert_valid("5.add(number: -3)", "2");
}

#[test]
fn numeric_conversions_do_not_silently_become_zero() {
    // power requires a whole in-range exponent
    assert_invalid("2.power(1.5)");
    assert_invalid("2.power(\"1\")");
    assert_invalid("2.power(99999999999999999999999999999999999999)");
    // round-to requires whole in-range decimal places
    assert_invalid("8.755.round-to(1.5)");
    assert_invalid("8.755.round-to(99999999999999999999999999999999)");
    // list indices require positive whole in-range numbers
    for expr in [
        "list(1).get(1.5)",
        "list(1).get(-1)",
        "list(1).get(99999999999999999999999999999999)",
        "list(1).set(1.5, 2)",
        "list(1).set(-1, 2)",
        "list(1).set(99999999999999999999999999999999, 2)",
    ] {
        assert_invalid(expr);
    }
    // repeated-list count requires a positive whole in-range number
    assert_invalid("repeated-list(1, 1.5)");
    assert_invalid("repeated-list(1, -1)");
    assert_invalid("repeated-list(1, 0)");
    assert_invalid("repeated-list(1, 99999999999999999999999999999999)");
    // root and modulo are explicit about invalid operands
    assert_invalid("9.root(1.5)");
    assert_invalid("9.root(-1)");
    assert_invalid("9.root(99999999999999999999999999999999)");
    assert_invalid("7.modulo(0)");
}

#[test]
fn number_power_root_and_exactness_edges() {
    let cases = [
        ("2.power(-1)", "0.5"),
        ("2.power(0)", "1"),
        ("(-2).power(3)", "-8"),
        ("4.root(2)", "2"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("2.root(2)");
    assert_invalid("2.root(-1)");
    assert_invalid("2.root(0)");
    assert_invalid("2.root(1.5)");
}

#[test]
fn list_get_set_replace_and_add_edges() {
    assert_invalid("list(1, 2).get(0)");
    assert_invalid("list(1, 2).get(3)");
    assert_invalid("list(1, 2).get(-1)");
    assert_invalid("list(1, 2).set(0, 9)");
    assert_invalid("list(1, 2).set(3, 9)");
    assert_invalid("list(1, 2).set(1.5, 9)");
    assert_invalid("list(1, 2).replace(1, \"x\")");
    assert_invalid("list(1, 2).replace(\"x\", 1)");
    assert_valid("list(1, 2).replace(9, 3)", "list(1, 2)");
    assert_valid("list(1, 2).replace(1, 1)", "list(1, 2)");
    assert_invalid("list().add(1)");
    assert_invalid("list(1).fill(\"x\", 2)");
    assert_invalid("list(1).has-items");
}

#[test]
fn nested_it_expressions_shadow_outer_it() {
    let value = evaluate_formula(
        "list(list(1, 2), list(3)).transform(it.transform(it.as-text))",
        &ctx(),
    )
    .unwrap();
    assert_eq!(
        value,
        RuntimeValue::List(vec![
            RuntimeValue::List(vec![
                RuntimeValue::Text("1".into()),
                RuntimeValue::Text("2".into())
            ]),
            RuntimeValue::List(vec![RuntimeValue::Text("3".into())]),
        ])
    );
}

#[test]
fn unicode_and_whitespace_edges() {
    assert_valid("\"Hello, 世界 🍑\".count", "11");
    assert_valid("\"Hello, 世界 🍑\"", "Hello, 世界 🍑"); // eval_text returns raw, not to_meloc; check value separately
    let value = evaluate_formula(r#""Hello, 世界 🍑""#, &ctx()).unwrap();
    assert_eq!(value.to_meloc(), "\"Hello, 世界 🍑\"");
    assert_valid("\" \n\t hi \n\t \".trimmed", "hi");
    assert_valid(
        "\"   hola       que tal?    \".spaces-collapsed",
        " hola que tal? ",
    );
}

#[test]
fn spaces_collapsed_collapses_any_whitespace() {
    assert_valid(
        "\" \n\t hola \n\t  que\ttal? \n \".spaces-collapsed",
        " hola que tal? ",
    );
}

#[test]
fn replace_can_limit_count_and_aliases_work() {
    let cases = [
        (r#""banana".replace("a", "o")"#, "bonono"),
        (r#""banana".replace("a", "o", 1)"#, "bonana"),
        (
            r#""banana".replace(occurrence: "a", replacement: "o", count: 1)"#,
            "bonana",
        ),
        (
            r#""banana".replace(occurrence: "a", replacement: "o", count: 2)"#,
            "bonona",
        ),
        (r#""banana".replace("a", "o", 1)"#, "bonana"),
        ("list(1, 1, 2, 1).replace(1, 9)", "list(9, 9, 2, 9)"),
        ("list(1, 1, 2, 1).replace(1, 9, 1)", "list(9, 1, 2, 1)"),
        (
            "list(1, 1, 2, 1).replace(occurrence: 1, replacement: 9, count: 2)",
            "list(9, 9, 2, 1)",
        ),
        ("list(1, 1, 2, 1).replace(1, 9)", "list(9, 9, 2, 9)"),
    ];
    for (expr, expected) in cases {
        assert_valid(expr, expected);
    }
    assert_invalid("\"banana\".replace(\"a\", \"o\", -1)");
    assert_invalid("\"banana\".replace(\"a\", \"o\", 1.5)");
    assert_invalid("list(1, 1).replace(1, 2, -1)");
    assert_invalid("\"banana\".replace(\"a\", \"o\", 0)");
    assert_invalid("list(1, 1).replace(1, 2, 0)");
    assert_invalid("list(1, 1).replace(1, 2, 1.5)");
}

#[test]
fn empty_texts_and_lists_are_none() {
    let none = [
        r#""""#,
        "list()",
        r#""  ".trimmed"#,
        r#""a".replace("a", "")"#,
        r#""a".replace("a", none)"#,
        r#""a".replace("a")"#,
        r#""a".replace(occurrence: "a", count: 1)"#,
        "list(1, 2).filter(it > 5)",
    ];
    for expr in none {
        assert_eq!(eval_value(expr), RuntimeValue::None, "expr: {expr}");
    }
    assert_valid("\"\" = none", "yes");
    assert_valid("list() = none", "yes");
    assert_valid("\"\" = some", "no");
    assert_valid("list(\"a\", \"\") = list(\"a\", none)", "yes");
    assert_valid("\"a,,b\".split(\",\")", "list(a, none, b)");
    // an optional input may be omitted, and none is the same as omitting it
    assert_valid("\"banana\".replace(\"a\", \"o\", none)", "bonono");
}

#[test]
fn none_is_not_converted_into_text() {
    assert_invalid("\"a\".add(\"\")");
    assert_invalid("\"a\".contains(none)");
    assert_invalid("list(\"a\", \"b\").join-as-text(\"\")");
    assert_invalid("list(\"a\", none).as-text");
    assert_invalid("\"Hello, {none}!\"");
}

#[test]
fn there_is_only_one_way_to_replace() {
    for formula in [
        r#""a".replace-all("a", "b")"#,
        r#""a".replace-first("a", "b")"#,
        "list(1).replace-all(1, 2)",
        "list(1).as-list",
    ] {
        assert_invalid(formula);
    }
}

#[test]
fn roots_that_are_not_exact_are_rounded_right_after_them() {
    for (expr, expected) in [
        ("2.root(2).round-to(4)", "1.4142"),
        ("2.root(degree: 2).round-to(decimal-places: 4)", "1.4142"),
        ("(2.root(2)).round-to(4)", "1.4142"),
        ("2.root(2).round", "1"),
        ("3.root(2).round", "2"),
        ("2.root(2).round-up", "2"),
        ("2.root(2).round-down", "1"),
        ("(-2).root(3).round-to(3)", "-1.26"),
        ("(-2).root(3).round-up", "-1"),
        ("(-2).root(3).round-down", "-2"),
        ("1.divide(3).root(2).round-to(5)", "0.57735"),
        ("200000000.root(2).round-to(-3)", "14000"),
        // exact roots are rounded as any other number
        ("9.root(2).round-up", "3"),
        ("6.25.root(2).round", "3"),
        ("(-6.25).root(2.add(1)).round-to(1)", "-1.8"),
        ("(-3.375).root(3).round", "-2"),
        ("(-3.375).root(3).round-up", "-1"),
        (
            "list(1, 2, 3).transform(it.root(2).round-to(2))",
            "list(1, 1.41, 1.73)",
        ),
        ("2.root(2).round-to(4).multiply(100).round-to(2)", "141.42"),
        ("2.root(2).round-to(2).multiply(100)", "141"),
    ] {
        assert_valid(expr, expected);
    }
    for expr in [
        "2.root(2).add(1).round-to(4)",
        "2.root(2).as-text",
        "(-2).root(2).round",
        "2.root(0).round",
        "2.root(2).round-to(0.5)",
        "2.root(4000000000).round",
    ] {
        assert_invalid(expr);
    }
}
