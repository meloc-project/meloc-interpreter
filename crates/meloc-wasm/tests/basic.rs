use meloc_wasm::{WasmModule, evaluate};

const SOURCE: &str = r#"doctype: meloc@0.0.0/module
name: hello
output:
    type: text
    formula: "Hello, {person}!"
inputs:
    -
        name: person
        type: text?
        default-value: "world"
"#;

#[test]
fn parse_module_and_metadata() {
    let module = WasmModule::parse_module(SOURCE).unwrap();
    assert_eq!(module.name(), "hello");
    assert_eq!(module.doctype(), "meloc@0.0.0/module");
    assert_eq!(module.input_count(), 1);
    assert_eq!(module.input_name(0), Some("person".to_string()));
    assert_eq!(module.output_type(), Some("text".to_string()));
}

#[test]
fn evaluate_formula() {
    assert_eq!(evaluate("1.divide(3)").unwrap(), "0.3...");
}
