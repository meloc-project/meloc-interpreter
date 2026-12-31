use meloc_core::{parse_module, validate_module, validation};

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
fn validates_hello() {
    let module = parse_module(HELLO).unwrap();
    validate_module(&module).unwrap();
}

#[test]
fn rejects_other_specification_versions() {
    for version in [
        "0.0.0",
        "0.2.0",
        "1.0.0",
        "1.1.0",
        "0.10.0",
        "0.1.0-alpha",
        "0.1.1-rc.1",
    ] {
        let source = format!("doctype: meloc@{version}/module\nname: hello\n");
        let err = validate_module(&parse_module(&source).unwrap()).unwrap_err();
        assert!(err.message.contains("only supports 0.1.0"), "{err}");
    }
}

#[test]
fn accepts_compatible_specification_versions() {
    for version in ["0.1.0", "0.1.1", "0.1.12", "0.1.0+build.5"] {
        let source = format!("doctype: meloc@{version}/module\nname: hello\n");
        validate_module(&parse_module(&source).unwrap()).unwrap();
    }
}

#[test]
fn rejects_bad_doctype() {
    let src = "doctype: meloc@0/module\nname: hello\n";
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn rejects_unsafe_name() {
    let src = "doctype: meloc@0.1.0/module\nname: Hello\n";
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}

#[test]
fn rejects_duplicate_inputs() {
    let src = r#"doctype: meloc@0.1.0/module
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
    let src = r#"doctype: meloc@0.1.0/module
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
fn inputs_reject_default_value() {
    for type_expr in ["text", "text?"] {
        let src = format!(
            r#"doctype: meloc@0.1.0/module
name: hello
inputs:
    -
        name: person
        type: {type_expr}
        default-value: "world"
"#
        );
        let err = parse_module(&src).unwrap_err().to_string();
        assert!(
            err.contains("'default-value' does not exist"),
            "{type_expr}: {err}"
        );
    }
}

#[test]
fn output_formula_syntax_is_validated() {
    let src = r#"doctype: meloc@0.1.0/module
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
    let src = r#"doctype: meloc@0.1.0/module
name: hello
output:
    type: number
    formula: list(1, "a").count
"#;
    // syntactically valid, but type checking rejects multi-type lists
    let module = parse_module(src).unwrap();
    assert!(validate_module(&module).is_err());
}
