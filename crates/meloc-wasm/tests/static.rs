use meloc_wasm::{WasmModule, evaluate};

#[test]
fn wasm_parse_module_accepts_static() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
output:
    type: number
    formula: base.add(1)
"#;
    let module = WasmModule::parse_module(source).unwrap();
    assert_eq!(module.name(), "t");
    assert_eq!(module.output_type(), Some("number".to_string()));
    assert_eq!(module.input_count(), 0);
}

#[test]
fn wasm_evaluate_formula() {
    assert_eq!(evaluate("1.divide(3)").unwrap(), "0.3...");
}

#[cfg(target_arch = "wasm32")]
#[test]
fn wasm_execute_static_module() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
output:
    type: number
    formula: base.add(1)
"#;
    let module = WasmModule::parse_module(source).unwrap();
    let output = module.execute(JsValue::UNDEFINED).unwrap();
    assert_eq!(output, "11");
}
