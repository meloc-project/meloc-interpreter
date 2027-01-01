use meloc_core::{RuntimeValue, execute_module, parse_module};
use std::collections::BTreeMap;

const HELLO: &str = r#"doctype: meloc@0.1.0/module
name: hello

output:
    type: text
    formula: "Hello, {person}!"

inputs:
    -
        name: person
        type: text
"#;

#[test]
fn executes_hello() {
    let module = parse_module(HELLO).unwrap();
    let mut provided = BTreeMap::new();
    provided.insert("person".to_string(), "\"world\"".to_string());
    let result = execute_module(&module, &provided).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("Hello, world!".to_string()))
    );
}

#[test]
fn requires_input() {
    let module = parse_module(HELLO).unwrap();
    let provided = BTreeMap::new();
    assert!(execute_module(&module, &provided).is_err());
}

#[test]
fn rejects_unknown_input() {
    let module = parse_module(HELLO).unwrap();
    let mut provided = BTreeMap::new();
    provided.insert("foo".to_string(), "bar".to_string());
    assert!(execute_module(&module, &provided).is_err());
}

#[test]
fn evaluates_formula_interpolation() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let mut inputs = BTreeMap::new();
    inputs.insert("person".to_string(), RuntimeValue::Text("Ada".to_string()));
    let ctx = EvalContext::new(inputs, BTreeMap::new());
    let value = evaluate_formula(r#""Hi, {person}!""#, &ctx).unwrap();
    assert_eq!(value, RuntimeValue::Text("Hi, Ada!".to_string()));
}

#[test]
fn list_join_text() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula(r#"list("a", "b", "c").join-as-text(", ")"#, &ctx).unwrap(),
        RuntimeValue::Text("a, b, c".to_string())
    );
    assert_eq!(
        evaluate_formula(r#"list("a", "b").join-as-text(separator: "|")"#, &ctx).unwrap(),
        RuntimeValue::Text("a|b".to_string())
    );
    assert_eq!(
        evaluate_formula(r#"list("a", "b").join-as-text(separator: "|")"#, &ctx).unwrap(),
        RuntimeValue::Text("a|b".to_string())
    );
    assert!(evaluate_formula("list(1, 2).join-as-text(1)", &ctx).is_err());
    assert!(evaluate_formula(r#"list("a", 1).join-as-text(",")"#, &ctx).is_err());
}

#[test]
fn list_add_requires_same_item_type() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula("list(1, 2).add(3)", &ctx)
            .unwrap()
            .to_text(),
        "list(1, 2, 3)"
    );
    assert_eq!(
        evaluate_formula("list(1, 2).add(item: 3)", &ctx)
            .unwrap()
            .to_text(),
        "list(1, 2, 3)"
    );
    assert!(evaluate_formula("list(1, 2).add(\"3\")", &ctx).is_err());
    // constructor rejects multi-type lists before output type-checking
    assert!(evaluate_formula("list(1, \"1\")", &ctx).is_err());
    assert!(evaluate_formula("list(5, \" apples\").as-text", &ctx).is_err());
    assert_eq!(
        evaluate_formula("list(5.as-text, \" apples\").as-text", &ctx).unwrap(),
        RuntimeValue::Text("5 apples".to_string())
    );
}

#[test]
fn text_to_number() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula(r#""5".as-number"#, &ctx)
            .unwrap()
            .to_text(),
        "5"
    );
    assert_eq!(
        evaluate_formula(r#""-8.75".as-number"#, &ctx)
            .unwrap()
            .to_text(),
        "-8.75"
    );
    for text in ["abc", "5x"] {
        let value = evaluate_formula(&format!("\"{text}\".as-number"), &ctx).unwrap();
        assert_eq!(value.to_meloc(), "none");
    }
}

#[test]
fn none_and_some_have_no_attributes() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    for source in ["none.as-text", "some.as-text", "none.count", r#""".count"#] {
        assert!(evaluate_formula(source, &ctx).is_err(), "{source}");
    }
}

#[test]
fn allows_escaped_quotes_inside_text() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    let value = evaluate_formula(r#""Hello, my \"amigo\"!""#, &ctx).unwrap();
    assert_eq!(
        value,
        RuntimeValue::Text("Hello, my \"amigo\"!".to_string())
    );
}

#[test]
fn distinguishes_decimal_point_from_property_access() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    // decimal point inside a number
    assert_eq!(evaluate_formula("8.75", &ctx).unwrap().to_text(), "8.75");
    // dot before a letter is property access, not a decimal
    assert_eq!(
        evaluate_formula("5.as-text", &ctx).unwrap(),
        RuntimeValue::Text("5".to_string())
    );
    assert_eq!(
        evaluate_formula("8.75.as-text", &ctx).unwrap(),
        RuntimeValue::Text("8.75".to_string())
    );
}

#[test]
fn text_add_named_and_positional() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula(r#""You're cute ".add("some").add("how")"#, &ctx).unwrap(),
        RuntimeValue::Text("You're cute somehow".to_string())
    );
    assert_eq!(
        evaluate_formula(r#""a".add(text: "b")"#, &ctx).unwrap(),
        RuntimeValue::Text("ab".to_string())
    );
    assert_eq!(
        evaluate_formula(r#""a".add(text: "b")"#, &ctx).unwrap(),
        RuntimeValue::Text("ab".to_string())
    );
    // cannot mix named and positional
    assert!(evaluate_formula(r#""a".add("b", text: "c")"#, &ctx).is_err());
}

#[test]
fn some_keyword_semantics() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula("5 = some", &ctx).unwrap(),
        RuntimeValue::Assertion(true)
    );
    assert_eq!(
        evaluate_formula("no = some", &ctx).unwrap(),
        RuntimeValue::Assertion(true)
    );
    assert_eq!(
        evaluate_formula("none = some", &ctx).unwrap(),
        RuntimeValue::Assertion(false)
    );
    assert_eq!(
        evaluate_formula("yes = no", &ctx).unwrap(),
        RuntimeValue::Assertion(false)
    );
    assert_eq!(
        evaluate_formula("yes = \"yes\"", &ctx).unwrap(),
        RuntimeValue::Assertion(false)
    );
    assert_eq!(
        evaluate_formula("\"5\" = 5.as-text", &ctx).unwrap(),
        RuntimeValue::Assertion(true)
    );
    // `some` cannot be a concrete output/default value
    assert!(evaluate_formula("if 5 = some then yes else no", &ctx).is_ok());
}

#[test]
fn if_then_else_priority_and_embedding() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula("if (yes = yes) then (\"a\") else (\"b\")", &ctx).unwrap(),
        RuntimeValue::Text("a".to_string())
    );
    assert!(evaluate_formula("if yes then yes", &ctx).is_err());
    assert_eq!(
        evaluate_formula(r#""x{if no then \"a\" else \"b\"}y""#, &ctx).unwrap(),
        RuntimeValue::Text("xby".to_string())
    );
}

#[test]
fn validates_output_type() {
    let make = |output_type: &str, formula: &str| {
        format!(
            r#"doctype: meloc@0.1.0/module
name: t
output:
    type: {output_type}
    formula: {formula}
"#
        )
    };

    // valid
    for (t, f) in [
        ("number", "5"),
        ("text", "\"hi\""),
        ("assertion", "yes"),
        ("assertion?", "none"),
        ("text", "\"x\""),
    ] {
        let module = parse_module(&make(t, f)).unwrap();
        assert!(execute_module(&module, &BTreeMap::new()).is_ok(), "{t} {f}");
    }
    // invalid
    for (t, f) in [
        ("number", "\"5\""),
        ("text", "5"),
        ("assertion", "\"yes\""),
        ("assertion", "none"),
        ("text", "no"),
    ] {
        let module = parse_module(&make(t, f)).unwrap();
        assert!(
            execute_module(&module, &BTreeMap::new()).is_err(),
            "{t} {f}"
        );
    }
}

#[test]
fn validates_list_types_and_to_text() {
    use meloc_core::EvalContext;
    use meloc_core::evaluate_formula;
    let ctx = EvalContext::new(BTreeMap::new(), BTreeMap::new());
    assert_eq!(
        evaluate_formula(r#"list("a", "b", "c").as-text"#, &ctx).unwrap(),
        RuntimeValue::Text("abc".to_string())
    );
    assert_eq!(
        evaluate_formula("list(1, 2, 3).as-text", &ctx).unwrap(),
        RuntimeValue::Text("123".to_string())
    );

    let make = |output_type: &str, formula: &str| {
        format!(
            r#"doctype: meloc@0.1.0/module
name: t
output:
    type: {output_type}
    formula: {formula}
"#
        )
    };
    // list requires item type; no multi-type; nesting allowed
    for bad in ["list", "list(list)", "list(number, text)"] {
        let src = make("text", "\"x\""); // type checked in validate; use parse+validate
        let module = parse_module(&src.replace("type: text", &format!("type: {bad}"))).unwrap();
        assert!(meloc_core::validate_module(&module).is_err(), "{bad}");
    }
    let module = parse_module(&make("list(list(text))", r#"list(list("a"), list("b"))"#)).unwrap();
    assert!(execute_module(&module, &BTreeMap::new()).is_ok());
    // multi-type list rejected by output type-checking with item-level detail
    let module = parse_module(&make("list(number)", r#"list(1, "a")"#)).unwrap();
    let err = execute_module(&module, &BTreeMap::new())
        .unwrap_err()
        .to_string();
    assert_eq!(
        err,
        "error[type/mixed-types]: output: all the items of a list must have the same type, found [number], [text]"
    );
}

#[test]
fn executes_decimal_and_negative_numbers() {
    const SRC: &str = r#"doctype: meloc@0.1.0/module
name: num
output:
    type: text
    formula: "{value}"
inputs:
    -
        name: value
        type: number
"#;
    let module = parse_module(SRC).unwrap();
    for (raw, expected) in [
        ("-8.75", "-8.75"),
        ("8.75", "8.75"),
        ("5", "5"),
        ("-3", "-3"),
        ("600500400300200100", "600500400300200100"),
    ] {
        let mut provided = BTreeMap::new();
        provided.insert("value".to_string(), raw.to_string());
        let result = execute_module(&module, &provided).unwrap();
        assert_eq!(
            result.output,
            Some(RuntimeValue::Text(expected.to_string()))
        );
    }
}

#[test]
fn executes_assertion_input() {
    const SRC: &str = r#"doctype: meloc@0.1.0/module
name: assertion-hello

output:
    type: text
    formula: "The statement is {flag}!"

inputs:
    -
        name: flag
        type: assertion
"#;
    let module = parse_module(SRC).unwrap();
    let mut provided = BTreeMap::new();
    provided.insert("flag".to_string(), "yes".to_string());
    let result = execute_module(&module, &provided).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("The statement is yes!".to_string()))
    );
}

#[test]
fn rejects_invalid_assertion_input() {
    const SRC: &str = r#"doctype: meloc@0.1.0/module
name: assertion-hello
output:
    type: text
    formula: "The statement is {flag}!"
inputs:
    -
        name: flag
        type: assertion
"#;
    let module = parse_module(SRC).unwrap();
    for bad in [
        "true", "false", "1", "0", "\"yes\"", "\"no\"", "y", "nope", "",
    ] {
        let mut provided = BTreeMap::new();
        provided.insert("flag".to_string(), bad.to_string());
        assert!(execute_module(&module, &provided).is_err(), "{bad}");
    }
}

#[test]
fn executes_number_input() {
    const SRC: &str = r#"doctype: meloc@0.1.0/module
name: hello

output:
    type: text
    formula: "My favorite number is {favorite-number}!"

inputs:
    -
        name: favorite-number
        type: number
"#;
    let module = parse_module(SRC).unwrap();
    let mut provided = BTreeMap::new();
    provided.insert("favorite-number".to_string(), "9".to_string());
    let result = execute_module(&module, &provided).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("My favorite number is 9!".to_string()))
    );
}

#[test]
fn execute_module_shares_static_evaluation_with_validation() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: base
        access: open
        type: number
        value: 1
output:
    type: number
    formula: base.add(1)
"#;
    let module = meloc_core::parse_module(src).unwrap();
    let validated = meloc_core::validate_module_with_statics(&module).unwrap();
    let result = meloc_core::execute_module(&module, &BTreeMap::new()).unwrap();
    assert_eq!(validated.get("base").unwrap().to_text(), "1");
    assert_eq!(result.statics.get("base").unwrap().to_text(), "1");
    // `execute_module` uses the statics returned by validation; no second resolution occurs.
}

#[test]
fn text_newline_in_output_formula() {
    let src = r#"doctype: meloc@0.1.0/module
name: t
output:
    type: text
    formula: "line1\nline2"
"#;
    let module = parse_module(src).unwrap();
    let result = execute_module(&module, &BTreeMap::new()).unwrap();
    assert_eq!(
        result.output,
        Some(RuntimeValue::Text("line1\nline2".to_string()))
    );
}

#[test]
fn the_errors_of_all_the_inputs_are_numbered() {
    let module = parse_module(
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: weight
    type: number
    rules:
      max-value: 30
  -
    name: note
    type: text?
  -
    name: country
    type: text
  -
    name: tags
    type: list(text)
output:
  type: assertion
  formula: weight > 0 and note = some and country = some and tags = some
"#,
    )
    .unwrap();
    let run = |provided: &[(&str, &str)]| {
        let provided = (provided.iter())
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        execute_module(&module, &provided).unwrap_err()
    };
    let err = run(&[("weight", "40"), ("country", "5"), ("wieght", "1")]);
    assert_eq!(
        err.to_string(),
        "4 errors:\n\n\
         1. error[value/rule-not-met]: input 'weight': value is 40, but 'max-value' is 30\n\n\
         2. error[input/type-mismatch]: input 'country': value '5' is type [number], but 'text' was expected\n\n\
         3. error[input/missing]: input 'tags': it needs a value of type [list(text)], but none was provided\n\n\
         4. error[input/unknown]: input 'wieght': the module does not declare it"
    );
    assert_eq!(err.all().count(), 4);
    // a single error has no number
    assert_eq!(
        run(&[("weight", "1"), ("country", "\"ES\"")]).to_string(),
        "error[input/missing]: input 'tags': it needs a value of type [list(text)], but none was provided"
    );
}

#[test]
fn the_errors_of_the_inputs_of_a_test_have_its_place() {
    let module = parse_module(
        r#"doctype: meloc@0.1.0/module
name: t
inputs:
  -
    name: a
    type: number
  -
    name: b
    type: number
output:
  type: number
  formula: a.add(b)
tests:
  -
    expected-output: 3
"#,
    )
    .unwrap();
    let err = meloc_core::validate_module(&module).unwrap_err();
    let places: Vec<_> = err.all().map(|err| err.place.as_deref().unwrap()).collect();
    assert_eq!(
        places,
        ["tests, item 1: input 'a'", "tests, item 1: input 'b'"]
    );
}

/// A module with a private property, and a test that uses it.
fn with_secret(type_expr: &str, test_value: &str) -> String {
    format!(
        "doctype: meloc@0.1.0/module
name: secrets
output:
  type: {type_expr}
  formula: received
inputs:
  -
    name: received
    type: {type_expr}
static:
  -
    name: secret
    type: number
    value: 42
  -
    name: limit
    access: open
    type: number
    value: secret
structures:
  -
    name: point
    properties:
      -
        name: x
        type: number
selects:
  -
    name: kind
    options:
      - a
derived:
  -
    name: used
    access: open
    type: list(point)
    formula: list(point(x: kind.a.as-text.count))
tests:
  -
    inputs:
      received: {test_value}
    expected-output: {test_value}
"
    )
}

#[test]
fn an_input_from_outside_is_a_value() {
    let run = |type_expr: &str, test_value: &str, raw: &str| {
        let module = parse_module(&with_secret(type_expr, test_value)).unwrap();
        let provided = BTreeMap::from([("received".to_string(), raw.to_string())]);
        execute_module(&module, &provided).map(|result| result.output.unwrap().to_meloc())
    };
    for (type_expr, test_value, raw, expected) in [
        // a test can use static properties
        ("number", "secret", "5", "5"),
        ("number", "1", "-0.(3)", "-0.(3)"),
        ("kind", "kind.a", "kind.a", "kind.a"),
        ("point", "point(x: secret)", "point(x: 3)", "point(x: 3)"),
        (
            "list(number)",
            "list(1)",
            "repeated-list(1, 2)",
            "list(1, 1)",
        ),
        ("text?", "none", "none", "none"),
    ] {
        assert_eq!(run(type_expr, test_value, raw).unwrap(), expected, "{raw}");
    }
    for (type_expr, test_value, raw) in [
        ("number", "1", "secret"),
        ("number", "1", "limit"),
        ("number", "1", "2.add(3)"),
        ("number", "1", "if yes then 1 else 2"),
        ("list(number)", "list(1)", "list(1, secret)"),
        ("list(number)", "list(1)", "repeated-list(secret, 2)"),
        ("point", "point(x: 1)", "point(x: secret)"),
        ("text", "\"a\"", "\"{secret}\""),
        ("text", "\"a\"", "Ada"),
        ("text", "\"a\"", "kind.a.as-text"),
        ("assertion", "yes", "1 = 1"),
    ] {
        let err = run(type_expr, test_value, raw).expect_err(raw).to_string();
        assert!(err.contains("input/invalid-value"), "{raw}: {err}");
        assert!(!err.contains("42"), "{raw}: {err}");
    }
}

#[test]
fn a_windows_line_break_can_be_divided() {
    let source = HELLO.replace(
        "\"Hello, {person}!\"",
        "person.split(\"\\n\").count.as-text",
    );
    let module = parse_module(&source).unwrap();
    let provided = BTreeMap::from([("person".to_string(), "\"á\r\nb\"".to_string())]);
    let result = execute_module(&module, &provided).unwrap();
    assert_eq!(result.output, Some(RuntimeValue::Text("2".to_string())));
}
