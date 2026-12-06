use meloc_core::{execute_module, parse_module, validate_module, StaticAccess};
use std::collections::BTreeMap;

fn module(src: &str) -> meloc_core::Module {
    parse_module(src).unwrap()
}

#[test]
fn parses_static_properties() {
    let m = module(
        r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
    -
        name: greeting
        type: text
        access: private
        value: "hello"
output:
    type: number
    formula: base
"#,
    );
    assert_eq!(m.statics.len(), 2);
    assert_eq!(m.statics[0].name, "base");
    assert_eq!(m.statics[0].type_expr, "number");
    assert_eq!(m.statics[0].access, StaticAccess::Open);
    assert_eq!(m.statics[0].value, "10");
    assert_eq!(m.statics[1].access, StaticAccess::Private);
    validate_module(&m).unwrap();
}

#[test]
fn statics_are_evaluated_in_order_before_inputs() {
    let m = module(
        r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
    -
        name: doubled
        type: number
        value: base.add(10)
output:
    type: number
    formula: doubled.add(extra)
inputs:
    -
        name: extra
        type: number
        # no default; not used in static evaluation
"#.replace("        # no default; not used in static evaluation\n", "").as_str(),
    );
    let mut provided = BTreeMap::new();
    provided.insert("extra".to_string(), "5".to_string());
    let result = execute_module(&m, &provided).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "25");
    assert_eq!(result.statics.get("base").unwrap().to_text(), "10");
    assert_eq!(result.statics.get("doubled").unwrap().to_text(), "20");
}

#[test]
fn static_value_cannot_reference_inputs_or_later_statics() {
    // static referencing an input name is unknown because inputs load later
    let src = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: x
        type: number
        value: extra
inputs:
    -
        name: extra
        type: number
output:
    type: number
    formula: x
"#;
    assert!(validate_module(&module(src)).is_err());

    // static referencing a later static is unknown
    let src = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: x
        type: number
        value: y
    -
        name: y
        type: number
        value: 1
output:
    type: number
    formula: x
"#;
    assert!(validate_module(&module(src)).is_err());
}

#[test]
fn input_default_value_can_reference_statics() {
    let m = module(
        r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
inputs:
    -
        name: extra
        type: number?
        default-value: base.add(5)
output:
    type: number
    formula: extra
"#,
    );
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "15");
}

#[test]
fn output_formula_can_reference_statics() {
    let m = module(
        r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: greeting
        type: text
        value: "hello"
output:
    type: text
    formula: greeting.add("!")
"#,
    );
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "hello!");
}

#[test]
fn static_type_mismatch_is_rejected() {
    let m = module(
        r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: "10"
output:
    type: number
    formula: base
"#,
    );
    assert!(validate_module(&m).is_err());
}

#[test]
fn static_name_cannot_collide_with_input_or_other_static() {
    let src = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
inputs:
    -
        name: x
        type: number
"#;
    assert!(validate_module(&module(src)).is_err());

    let src = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
    -
        name: x
        type: number
        value: 2
"#;
    assert!(validate_module(&module(src)).is_err());
}
