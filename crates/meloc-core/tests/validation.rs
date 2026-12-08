use meloc_core::{parse_module, validate_module, validation};

const HELLO: &str = r#"doctype: meloc@0.0.0/module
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
fn validates_hello() {
    let module = parse_module(HELLO).unwrap();
    validate_module(&module).unwrap();
}

#[test]
fn rejects_bad_doctype() {
    let src = "doctype: meloc@0/module\nname: hello\n";
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn rejects_unsafe_name() {
    let src = "doctype: meloc@0.0.0/module\nname: Hello\n";
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn rejects_duplicate_inputs() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: person
        type: text
    -
        name: person
        type: text
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn validates_type_expressions() {
    for expr in [
        "text",
        "text?",
        "number",
        "list(text)",
        "list(list(number?)?)?",
    ] {
        validation::validate_type_expr(expr).unwrap();
    }
    for expr in [
        "",
        "foo",
        "list",
        "list()",
        "text ?",
        "list(text",
        "number?extra",
    ] {
        assert!(validation::validate_type_expr(expr).is_err(), "{expr}");
    }
}

#[test]
fn rejects_reserved_input_name() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: yes
        type: text
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn optional_input_requires_default() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: person
        type: text?
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn non_optional_input_rejects_default() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: person
        type: text
        default-value: "world"
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn optional_assertion_rejects_non_assertion_default() {
    for bad in [
        "1",
        "0",
        "\"yes\"",
        "\"no\"",
        "true",
        "false",
        "world",
        "\"world\"",
    ] {
        let src = format!(
            r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: answer
        type: assertion?
        default-value: {bad}
"#
        );
        let module = parse_module(&src).unwrap();
        assert!(validate_module(&module).is_err(), "{bad}");
    }
}

#[test]
fn none_is_valid_only_for_optional_types() {
    for type_expr in ["number?", "text?", "assertion?", "list(number)?"] {
        let src = format!(
            r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: value
        type: {type_expr}
        default-value: none
"#
        );
        let module = parse_module(&src).unwrap();
        validate_module(&module).unwrap();
    }
    // non-optional type cannot have default-value, and none doesn't match
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: value
        type: number
        default-value: none
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn some_is_not_an_acceptable_value() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: value
        type: number?
        default-value: some
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn default_type_mismatch_message_reports_actual_type() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: answer
        type: assertion?
        default-value: "yes"
"#;
    let module = parse_module(src).unwrap();
    let err = validate_module(&module).unwrap_err().to_string();
    assert_eq!(
        err,
        "Type mismatch: input 'answer': default-value '\"yes\"' is type [text], but 'assertion?' was expected"
    );
}

#[test]
fn optional_assertion_accepts_yes_no_default() {
    for good in ["yes", "no"] {
        let src = format!(
            r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: answer
        type: assertion?
        default-value: {good}
"#
        );
        let module = parse_module(&src).unwrap();
        validate_module(&module).unwrap();
    }
}

#[test]
fn optional_input_with_default_validates() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
inputs:
    -
        name: person
        type: text?
        default-value: "world"
output:
    type: text
    formula: "Hello, {person}!"
"#;
    let module = parse_module(src).unwrap();
    validate_module(&module).unwrap();
}
#[test]
fn output_formula_syntax_is_validated() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
output:
    type: number
    formula: 1.add(2
"#;
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn output_formula_not_only_non_empty() {
    let src = r#"doctype: meloc@0.0.0/module
name: hello
output:
    type: number
    formula: list(1, "a").count
"#;
    // syntactically valid, but runtime evaluation would reject multi-type construction
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_ok());
}
