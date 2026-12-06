use meloc_core::{parse_module, load_module};
use std::path::PathBuf;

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
fn parses_hello_from_source() {
    let module = parse_module(HELLO).expect("hello should parse");
    assert_eq!(module.doctype, "meloc@0.0.0/module");
    assert_eq!(module.name, "hello");
    assert_eq!(module.inputs.len(), 1);
    assert_eq!(module.inputs[0].name, "person");
    assert_eq!(module.inputs[0].type_expr, "text");
    assert!(module.inputs[0].default_value.is_none());
    let output = module.output.expect("output present");
    assert_eq!(output.type_expr, "text");
    assert_eq!(output.formula, "\"Hello, {person}!\"");
}

#[test]
fn rejects_missing_doctype() {
    let src = "name: hello\n";
    assert!(parse_module(src).is_err());
}

#[test]
fn rejects_unknown_field() {
    let src = "doctype: meloc@0.0.0/module\nname: hello\nfoo: bar\n";
    assert!(parse_module(src).is_err());
}

#[test]
fn loads_hello_file() {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("../../hello.meloc");
    let module = load_module(&path).expect("hello.meloc should load");
    assert_eq!(module.name, "hello");
}