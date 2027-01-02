//! Obligations of the specification that no other test file covers.

use meloc_core::{ErrorCode, MelocDiagnostic, execute_module, parse_module};
use std::collections::BTreeMap;

fn run(body: &str) -> Result<String, MelocDiagnostic> {
    let module = parse_module(&format!("doctype: meloc@0.1.0/module\nname: t\n{body}"))?;
    execute_module(&module, &BTreeMap::new())
        .map(|result| result.output.map_or(String::new(), |v| v.to_text()))
}

fn formula(type_expr: &str, formula: &str) -> Result<String, MelocDiagnostic> {
    run(&format!(
        "output:\n  type: {type_expr}\n  formula: {formula}\n"
    ))
}

fn structure(properties: &[(&str, &str)]) -> String {
    let properties: String = properties
        .iter()
        .map(|(name, type_expr)| {
            format!("      -\n        name: {name}\n        type: {type_expr}\n")
        })
        .collect();
    format!("properties:\n{properties}")
}

#[test]
fn empty_lists_are_rejected() {
    for field in ["inputs", "static", "derived", "selects", "structures"] {
        let err = run(&format!("{field}:\n  []\n")).unwrap_err().to_string();
        assert!(
            err.contains(&format!("field '{field}' must not be empty")),
            "{err}"
        );
    }
    let err = run("structures:\n  -\n    name: p\n    properties:\n      []\n").unwrap_err();
    assert!(err.to_string().contains("must not be empty"), "{err}");
    let err = run("structures:\n  -\n    name: p\n").unwrap_err();
    assert!(err.to_string().contains("missing required field"), "{err}");
}

#[test]
fn structures_have_no_text_form() {
    let person = format!(
        "structures:\n  -\n    name: person\n    {}",
        structure(&[("name", "text")])
    );
    for source in [
        "list(person(name: \"Ada\")).as-text",
        "list(person(name: \"Ada\")).join-as-text(\", \")",
        "list(list(person(name: \"Ada\"))).as-text",
        "\"{list(person(name: \\\"Ada\\\"))}\"",
    ] {
        let err = run(&format!(
            "{person}output:\n  type: text\n  formula: {source}\n"
        ))
        .unwrap_err();
        assert!(
            err.to_string()
                .contains("structure 'person' has no 'as-text'"),
            "{err}"
        );
    }
}

#[test]
fn unknown_escape_sequences_are_rejected() {
    for text in [r#""a\tb""#, r#""\u0041""#, r#""{\t}""#, r#""\ ""#] {
        let err = formula("text", text).unwrap_err().to_string();
        assert!(err.contains("unknown escape sequence"), "{text}: {err}");
    }
    assert_eq!(formula("text", r#""\n\"\\\{\}""#).unwrap(), "\n\"\\{}");
}

#[test]
fn the_specification_version_is_exposed() {
    let module = parse_module("doctype: meloc@0.1.0/module\nname: t\n").unwrap();
    assert_eq!(module.meloc_version(), "0.1.0");
}

#[test]
fn execution_errors_say_where_and_why() {
    let property = |field: &str, key: &str| {
        format!(
            "{field}:\n  -\n    name: a\n    access: open\n    type: number\n    {key}: 1.divide(0)\n"
        )
    };
    for (body, place) in [
        (property("static", "value"), "static 'a'"),
        (property("derived", "formula"), "derived 'a'"),
        (
            "output:\n  type: number\n  formula: 1.divide(0)\n".to_string(),
            "output",
        ),
    ] {
        let err = run(&body).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValueDivisionByZero);
        assert_eq!(
            err.to_string(),
            format!("error[value/division-by-zero]: {place}: division by zero")
        );
    }
    // an error inside a named input keeps its cause
    let err = formula("number", "2.power(of: 1.divide(0))").unwrap_err();
    assert!(err.to_string().contains("division by zero"), "{err}");
}

#[test]
fn other_errors_say_where() {
    let err = run("derived:\n  -\n    name: a\n    type: foo\n    formula: 1\n").unwrap_err();
    assert_eq!(
        err.to_string(),
        "error[declaration/unknown-type]: derived 'a': unknown type 'foo'"
    );

    let module = parse_module(
        "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: a\n    type: number\noutput:\n  type: number\n  formula: a\n",
    )
    .unwrap();
    for value in ["\"x\"", "1.divide(0)", "1.add("] {
        let provided = BTreeMap::from([("a".to_string(), value.to_string())]);
        let err = execute_module(&module, &provided).unwrap_err();
        assert!(err.to_string().contains("input 'a': "), "{err}");
        assert!(err.code.as_str().starts_with("input/"), "{err}");
    }
}

#[test]
fn structure_properties_have_no_access() {
    let body = format!(
        "structures:\n  -\n    name: p\n    {}        access: private\n",
        structure(&[("x", "number")])
    );
    let err = run(&body).unwrap_err().to_string();
    assert!(err.contains("unexpected field 'access'"), "{err}");
}

#[test]
fn structures_cannot_require_themselves() {
    let module = |a: &str, b: &str| {
        run(&format!(
            "inputs:\n  -\n    name: first\n    type: a?\n  -\n    name: second\n    type: b?\noutput:\n  type: assertion\n  formula: first = some or second = some\nstructures:\n  -\n    name: a\n    {}  -\n    name: b\n    {}",
            structure(&[("x", a)]),
            structure(&[("y", b)])
        ))
    };
    for (a, b, path) in [
        ("a", "number", "a → a"),
        ("list(a)", "number", "a → a"),
        ("b", "a", "a → b → a"),
        ("b", "list(list(a))", "a → b → a"),
    ] {
        let err = module(a, b).unwrap_err().to_string();
        assert!(
            err.contains(&format!("cannot require itself: {path};")),
            "{err}"
        );
    }
    for (a, b) in [
        ("a?", "number"),
        ("list(a?)", "a"),
        ("list(a)?", "a"),
        ("b", "a?"),
    ] {
        module(a, b).unwrap_or_else(|err| panic!("{a} | {b}: {err}"));
    }
}

#[test]
fn values_that_are_too_big_are_rejected() {
    for source in [
        "repeated-list(1, 10000000000).count",
        "repeated-list(1, 1000001).count",
        "repeated-list(repeated-list(1, 100000), 100000).count",
        "2.power(2000000000)",
        "2.power(-2000000000)",
        "1.round-to(2000000000)",
    ] {
        let err = formula("number", source).unwrap_err().to_string();
        assert!(err.contains("this interpreter"), "{source}: {err}");
    }
    assert_eq!(
        formula("number", "repeated-list(1, 1000000).count").unwrap(),
        "1000000"
    );
    assert_eq!(formula("number", "1.power(1000000)").unwrap(), "1");
}

#[test]
fn operations_follow_their_precedence() {
    for (source, expected) in [
        ("yes or (yes and no)", "yes"),
        ("(yes or yes) and no", "no"),
        ("no and no and yes", "no"),
        ("yes or no or no", "yes"),
        ("not yes and no", "no"),
        ("not no or yes", "yes"),
        ("not (yes and no)", "yes"),
        ("1 < 2 = yes", "yes"),
        ("1 = 1 and 2 > 1", "yes"),
        ("(not yes) = no", "yes"),
        ("not (yes = none)", "yes"),
        ("(not yes) = none", "no"),
        ("not not yes", "yes"),
        ("not \"a\".contains(\"b\")", "yes"),
    ] {
        assert_eq!(formula("assertion", source).unwrap(), expected, "{source}");
    }
    // `not` denies the whole equality or comparison that follows it
    for (source, expected) in [
        ("not 1 = 2", "yes"),
        ("not 1 != 2", "no"),
        ("not 1 > 2", "yes"),
        ("not 1 <= 2", "no"),
        ("not yes = no", "yes"),
        ("not yes = none", "yes"),
        ("(not yes) = none", "no"),
        ("not none = some", "yes"),
        ("not not 1 = 2", "no"),
        ("not 1 < 2 = yes", "no"),
        ("not 1 = 2 and 1 = 1", "yes"),
        ("1 = 1 and not 1 = 2", "yes"),
        ("not 1 = 1 or 2 = 2", "yes"),
        ("yes = (not no)", "yes"),
    ] {
        assert_eq!(formula("assertion", source).unwrap(), expected, "{source}");
    }
    for source in [
        "yes = not no",
        "yes != not no",
        "1 > not no",
        "yes and yes = not no",
    ] {
        let err = formula("assertion", source).unwrap_err();
        assert_eq!(
            err.code,
            ErrorCode::SyntaxAmbiguousOperation,
            "{source}: {err}"
        );
        assert!(err.message.contains("'a = (not b)'"), "{source}: {err}");
    }
    for source in ["not 1", "(not 1) = 2", "not not", "not 1 > yes"] {
        assert!(formula("assertion", source).is_err(), "{source}");
    }
}

#[test]
fn chained_equalities_need_parentheses() {
    for source in [
        "1 = 1 = 1",
        "1 != 2 = yes",
        "1 = 1 != no",
        "1 = 1 = 1 and yes",
        "not yes = no = yes",
    ] {
        let err = formula("assertion", source).unwrap_err().to_string();
        assert!(
            err.contains("chained equalities need parentheses"),
            "{source}: {err}"
        );
    }
    for (source, expected) in [
        ("(1 = 1) = no", "no"),
        ("(1 = 1) = yes", "yes"),
        ("1 = 1 and 1 = 1", "yes"),
        ("yes = (1 = 1)", "yes"),
    ] {
        assert_eq!(formula("assertion", source).unwrap(), expected, "{source}");
    }
}

/// Some read them from left to right, and others calculate `and` first.
#[test]
fn and_with_or_need_parentheses() {
    for (source, first, then) in [
        ("yes and yes or no", "and", "or"),
        ("yes or yes and no", "or", "and"),
        ("yes and yes and yes or no", "and", "or"),
        ("not yes or 1 = 1 and no", "or", "and"),
        ("(yes or no and yes) = no", "or", "and"),
        ("if yes or no and yes then yes else no", "or", "and"),
    ] {
        let err = formula("assertion", source).unwrap_err().to_string();
        let hint = format!("write '(a {first} b) {then} c' or 'a {first} (b {then} c)'");
        assert!(
            err.contains("syntax/ambiguous-operation") && err.contains(&hint),
            "{source}: {err}"
        );
    }
    // each `if` branch, parenthesis and input is another operation
    for source in [
        "if yes and no then yes or no else yes and yes",
        "(yes and no) or (yes and yes)",
        "yes and list(yes or no).contains(yes)",
    ] {
        assert_eq!(formula("assertion", source).unwrap(), "yes", "{source}");
    }
}

#[test]
fn logic_operations_skip_the_side_they_do_not_need() {
    for (source, expected) in [
        ("no and 1.divide(0) = 1", "no"),
        ("yes or 1.divide(0) = 1", "yes"),
        ("(no and 1.divide(0) = 1) or yes", "yes"),
    ] {
        assert_eq!(formula("assertion", source).unwrap(), expected, "{source}");
    }
    for source in ["yes and 1.divide(0) = 1", "no or 1.divide(0) = 1"] {
        assert!(formula("assertion", source).is_err(), "{source}");
    }
    // the types of both sides are always checked
    for source in ["no and 1", "yes or 1"] {
        let err = formula("assertion", source).unwrap_err().to_string();
        assert!(err.contains("expects [assertion]"), "{source}: {err}");
    }
}

#[test]
fn number_details() {
    for (source, expected) in [
        ("7.modulo(3)", "1"),
        ("(-7).modulo(3)", "2"),
        ("7.modulo(-3)", "-2"),
        ("(-7).modulo(-3)", "-1"),
        ("(-6).modulo(3)", "0"),
        ("(-5.5).modulo(2)", "0.5"),
        ("2.5.round", "3"),
        ("(-2.5).round", "-3"),
        ("0.125.round-to(2)", "0.13"),
        ("(-0.125).round-to(2)", "-0.13"),
        ("0.power(0)", "1"),
    ] {
        assert_eq!(formula("number", source).unwrap(), expected, "{source}");
    }
    for source in [
        "\" 5\".as-number",
        "\"5 \".as-number",
        "\"- 5\".as-number",
        "\"1 000\".as-number",
    ] {
        assert_eq!(formula("number?", source).unwrap(), "none", "{source}");
    }
}

#[test]
fn characters_are_what_a_person_sees() {
    for text in ["a", "ñ", "n\u{303}", "🍑", "👨‍👩‍👧", "🇪🇸", "👍🏽"] {
        assert_eq!(
            formula("number", &format!("\"{text}\".count")).unwrap(),
            "1",
            "{text}"
        );
        let list = formula("list(text)", &format!("\"{text}b\".as-list")).unwrap();
        let written = if text == "n\u{303}" { "ñ" } else { text };
        assert_eq!(list, format!("list({written}, b)"));
        run(&format!(
            "static:\n  -\n    name: a\n    access: open\n    type: text\n    value: \"{text}\"\n    rules:\n      count: 1\n"
        ))
        .unwrap();
    }
}

#[test]
fn attributes_do_not_accept_parentheses() {
    for source in ["1.round()", "\"a\".count()", "list(1).sum()"] {
        let err = formula("number", source).unwrap_err().to_string();
        assert!(
            err.contains("does not accept parentheses"),
            "{source}: {err}"
        );
    }
    let point = format!(
        "structures:\n  -\n    name: point\n    {}",
        structure(&[("x", "number")])
    );
    for source in ["point(x: 1).x()"] {
        let err = run(&format!(
            "{point}output:\n  type: number\n  formula: {source}\n"
        ))
        .unwrap_err();
        assert!(
            err.to_string().contains("does not accept parentheses"),
            "{err}"
        );
    }
}

#[test]
fn as_number_only_reads_the_form_of_numbers() {
    for (text, expected) in [
        ("5", "5"),
        ("-5", "-5"),
        ("05", "5"),
        ("8.75", "8.75"),
        ("-0.(3)", "-0.(3)"),
        ("0.1(6)", "0.1(6)"),
    ] {
        let result = formula("number?", &format!("\"{text}\".as-number"));
        assert_eq!(result.expect(text), expected);
    }
    for text in [
        ".", "-", "+", "-.", "5.", ".5", "+5", "--5", "+-5", "...", "5...", "0.3...", "5(3)",
        "0.()", "0.(3", "0.3)", "0.(3)4", "0.(-3)", "1.2.3", "1/2", "٣",
    ] {
        let result = formula("number?", &format!("\"{text}\".as-number"));
        assert_eq!(result.expect(text), "none", "{text}");
    }
}

#[test]
fn a_converted_text_must_be_checked_before_using_it() {
    for (type_expr, source, reason, solution) in [
        (
            "number",
            "\"12\".as-number.multiply(2)",
            "'as-number' returns none when the text is not a number",
            "derived property",
        ),
        (
            "number",
            "\"12\".as-number",
            "'as-number' returns none when the text is not a number",
            "'number' was expected",
        ),
        (
            "number",
            "2.multiply(\"12\".as-number)",
            "'as-number' returns none when the text is not a number",
            "derived property",
        ),
        (
            "text",
            "if \"yes\".as-assertion then \"a\" else \"b\"",
            "'as-assertion' returns none when the text is not 'yes' or 'no'",
            "derived property",
        ),
        (
            "list(number)",
            "list(\"1\", \"x\").transform(it.as-number.add(1))",
            "'as-number' returns none when the text is not a number",
            "'transform(it.as-number).filter(it = some)'",
        ),
    ] {
        let err = formula(type_expr, source).expect_err(source);
        assert_eq!(err.code, ErrorCode::TypePossiblyNone, "{source}");
        assert!(err.to_string().contains(reason), "{err}");
        assert!(err.to_string().contains(solution), "{err}");
    }
    assert_eq!(
        formula(
            "list(number)?",
            "list(\"1\", \"x\").transform(it.as-number).filter(it = some)"
        )
        .unwrap(),
        "list(1)"
    );
}

#[test]
fn characters_with_several_encodings_are_unified() {
    // the first `é` is one code point, and the second one is a letter and an accent
    for expr in [
        "\"Jos\u{e9}\" = \"Jose\u{301}\"",
        "list(\"Jos\u{e9}\").contains(\"Jose\u{301}\")",
        "\"Jose\u{301}\".contains(\"\u{e9}\")",
        "not \"Jose\u{301}\".starts-with(\"Jose\")",
        "\"Jose\u{301}\".replace(\"\u{e9}\", \"e\") = \"Jose\"",
        "\"ae\u{301}b\".split(\"\u{e9}\").count = 2",
        "\"{1.as-text}e\u{301}\" = \"1\u{e9}\"",
        // texts that only need it after joining them
        "\"Jose\".add(\"\u{301}\") = \"Jos\u{e9}\"",
        "list(\"Jose\", \"\u{301}\").as-text = \"Jos\u{e9}\"",
        "list(\"e\", \"e\").join-as-text(\"\u{301}\") = \"\u{e9}e\"",
        "\"Josx\".replace(\"x\", \"e\u{301}\") = \"Jos\u{e9}\"",
        // other alphabets
        "\"\u{1112}\u{1161}\u{11ab}\" = \"\u{d55c}\"",
        "\"\u{212b}\" = \"\u{c5}\"",
        // different characters are not unified, even if they look alike
        "\"\u{410}\" != \"A\"",
        "\"a\u{a0}b\" != \"a b\"",
        "\"\u{fb01}n\" != \"fin\"",
    ] {
        assert_eq!(formula("assertion", expr).as_deref(), Ok("yes"), "{expr}");
    }
    assert_eq!(formula("text", "\"Jose\u{301}\"").unwrap(), "Jos\u{e9}");

    let module = parse_module("doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: a\n    type: text\noutput:\n  type: text\n  formula: a\n").unwrap();
    let inputs = BTreeMap::from([("a".to_string(), "\"Jose\u{301}\"".to_string())]);
    let output = execute_module(&module, &inputs).unwrap().output.unwrap();
    assert_eq!(output.to_text(), "Jos\u{e9}");
}

#[test]
fn only_whole_characters_are_found_in_a_text() {
    for (type_expr, source, expected) in [
        ("assertion", r#""👨‍👩‍👧".contains("👨")"#, "no"),
        ("assertion", r#""👨‍👩‍👧".starts-with("👨")"#, "no"),
        ("assertion", r#""👨‍👩‍👧".ends-with("👧")"#, "no"),
        ("assertion", r#""a👨‍👩‍👧b".contains("👨‍👩‍👧")"#, "yes"),
        ("assertion", r#""👨👨‍👩‍👧".starts-with("👨")"#, "yes"),
        ("assertion", r#""👍🏽".contains("👍")"#, "no"),
        ("text?", r#""👨‍👩‍👧👨".replace("👨", "x")"#, "👨‍👩‍👧x"),
        ("text?", r#""ñañaña".replace("ñ", "n", 2)"#, "nanaña"),
        ("text?", r#""aaaa".replace("aa", "b", 1)"#, "baa"),
        ("number", r#""👨‍👩‍👧".split("👩").count"#, "1"),
        ("number", r#""á🍑b🍑".split("🍑").count"#, "3"),
    ] {
        assert_eq!(formula(type_expr, source).unwrap(), expected, "{source}");
    }
}

#[test]
fn a_number_with_decimals_is_neither_even_nor_odd() {
    for source in ["2.5.is-odd", "2.5.is-even", "0.(3).is-odd", "(-1.5).is-odd"] {
        assert_eq!(formula("assertion", source).unwrap(), "no", "{source}");
    }
    assert_eq!(formula("assertion", "(-3).is-odd").unwrap(), "yes");
}

#[test]
fn numbers_and_calls_are_written_in_a_single_way() {
    for source in [
        "007",
        "00",
        "-01",
        "00.5",
        "1.add(2,)",
        "list(1,).sum",
        "list(,).count",
    ] {
        let err = formula("number", source).expect_err(source).to_string();
        assert!(err.contains("syntax/unexpected-token"), "{source}: {err}");
    }
    for (source, expected) in [
        ("0", "0"),
        ("0.50", "0.5"),
        ("10", "10"),
        ("1234.round-to(-2)", "1200"),
        ("2.power(-2)", "0.25"),
    ] {
        assert_eq!(formula("number", source).unwrap(), expected, "{source}");
    }
}

#[test]
fn an_if_inside_an_operation_needs_parentheses() {
    assert!(formula("assertion", "yes and if yes then yes else no").is_err());
    let source = "yes and (if yes then yes else no)";
    assert_eq!(formula("assertion", source).unwrap(), "yes");
    assert_eq!(
        formula("number", "1.add(if yes then 1 else 2)").unwrap(),
        "2"
    );
}

#[test]
fn numbers_become_texts_with_fixed_decimals() {
    for (source, expected) in [
        ("3.5.round-as-text(2)", "3.50"),
        ("4.round-as-text(2)", "4.00"),
        ("2.675.round-as-text(2)", "2.68"),
        ("(-3.5).round-as-text(2)", "-3.50"),
        ("(-0.125).round-as-text(2)", "-0.13"),
        // a number that is rounded to zero has no sign
        ("(-0.004).round-as-text(2)", "0.00"),
        ("2.5.round-as-text(0)", "3"),
        ("0.round-as-text(0)", "0"),
        ("1234.round-as-text(-2)", "1200"),
        ("1.divide(10007).round-as-text(4)", "0.0001"),
        ("3.5.round-as-text(2, \",\")", "3,50"),
        ("1234.5.round-as-text(2, \",\", \".\")", "1.234,50"),
        ("999.995.round-as-text(2, \".\", \",\")", "1,000.00"),
        ("(-123456).round-as-text(0, \".\", \" \")", "-123 456"),
        ("123.round-as-text(0, \".\", \",\")", "123"),
        (
            "1234567.round-as-text(decimal-places: 1, thousands-separator: \",\")",
            "1,234,567.0",
        ),
        // without a value, as when it is omitted
        ("3.5.round-as-text(2, none, none)", "3.50"),
        ("3.5.round-as-text(2, \"\")", "3.50"),
        // it also rounds a root
        ("2.root(2).round-as-text(4)", "1.4142"),
        ("(-2).root(3).round-as-text(3, \",\")", "-1,260"),
    ] {
        assert_eq!(formula("text", source).unwrap(), expected, "{source}");
    }
}

#[test]
fn separators_cannot_make_a_number_misleading() {
    for (source, code) in [
        ("1234.round-as-text(2, \",\", \",\")", "value/out-of-range"),
        // the decimal separator is a point when it is omitted
        (
            "1234.round-as-text(decimal-places: 0, thousands-separator: \".\")",
            "value/out-of-range",
        ),
        ("3.5.round-as-text(2, \"5\")", "value/out-of-range"),
        ("3.5.round-as-text(2, \"e\")", "value/out-of-range"),
        ("3.5.round-as-text(2, \"-\")", "value/out-of-range"),
        ("3.5.round-as-text(2, \", \")", "value/out-of-range"),
        ("3.5.round-as-text(0.5)", "value/not-whole"),
        ("3.5.round-as-text()", "type/missing-input"),
        ("3.5.round-as-text(2).add(1)", "type/mismatch"),
    ] {
        let err = formula("text", source).unwrap_err().to_string();
        assert!(err.contains(code), "{source}: {err}");
    }
}

#[test]
fn texts_continue_on_the_following_lines() {
    let lines = "output:\n  type: text\n  formula:\n    > \"one  \n    >   {1\n    >     .add(1)}\n    >\n    > three\"\n";
    let expected = "one  \n  2\n\nthree";
    assert_eq!(run(lines).unwrap(), expected);
    // the line breaks of the file do not change the text
    assert_eq!(run(&lines.replace('\n', "\r\n")).unwrap(), expected);
    let static_text = "output:\n  type: assertion\n  formula: letter = \"a\\nb\"\nstatic:\n  -\n    name: letter\n    type: text\n    value:\n      > \"a\n      > b\"\n";
    assert_eq!(run(static_text).unwrap(), "yes");
    let open = "output:\n  type: text\n  formula:\n    > \"a\n    > b\n";
    let err = run(open).unwrap_err().to_string();
    assert!(err.contains("syntax/unterminated-text"), "{err}");
}
