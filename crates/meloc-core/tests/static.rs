use meloc_core::{StaticAccess, execute_module, parse_module, validate_module};
use std::collections::BTreeMap;

fn module(src: &str) -> meloc_core::Module {
    parse_module(src).unwrap()
}

#[test]
fn parses_static_properties() {
    let m = module(
        r#"doctype: meloc@0.1.0/module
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
        r#"doctype: meloc@0.1.0/module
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
"#
        .replace("        # no default; not used in static evaluation\n", "")
        .as_str(),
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
    let src = r#"doctype: meloc@0.1.0/module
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
    let src = r#"doctype: meloc@0.1.0/module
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
fn fallback_for_omitted_input_can_reference_statics() {
    let m = module(
        r#"doctype: meloc@0.1.0/module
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
output:
    type: number
    formula: if extra = some then extra else base.add(5)
"#,
    );
    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "15");
}

#[test]
fn output_formula_can_reference_statics() {
    let m = module(
        r#"doctype: meloc@0.1.0/module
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
        r#"doctype: meloc@0.1.0/module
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
    let src = r#"doctype: meloc@0.1.0/module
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

    let src = r#"doctype: meloc@0.1.0/module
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

#[test]
fn static_supports_list_nested_optional_none_and_some_types() {
    let m = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: labels
        type: list(text)
        value: list("a", "b")
    -
        name: matrix
        type: list(list(number))
        value: list(list(1, 2), list(3))
    -
        name: maybe-number
        type: number?
        value: none
    -
        name: optional-items
        type: list(text?)?
        value: list("a", none)
output:
    type: list(list(number))
    formula: matrix
"#,
    );
    validate_module(&m).unwrap();

    let result = execute_module(&m, &BTreeMap::new()).unwrap();
    assert_eq!(result.statics["labels"].to_text(), "list(a, b)");
    assert_eq!(
        result.statics["matrix"].to_text(),
        "list(list(1, 2), list(3))"
    );
    assert_eq!(
        result.statics["maybe-number"],
        meloc_core::RuntimeValue::None
    );
    assert_eq!(result.statics["optional-items"].to_text(), "list(a, none)");

    // `some` can check presence, but cannot be a concrete static value.
    let presence = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number?
        value: none
output:
    type: assertion
    formula: x = some
"#,
    );
    let result = execute_module(&presence, &BTreeMap::new()).unwrap();
    assert_eq!(result.output.unwrap().to_text(), "no");

    let bad_some = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number?
        value: some
"#,
    );
    assert!(validate_module(&bad_some).is_err());
}

#[test]
fn static_optional_output_and_type_mismatch() {
    let m = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: value
        type: number?
        value: none
output:
    type: number?
    formula: value
"#,
    );
    assert!(execute_module(&m, &BTreeMap::new()).is_ok());

    let bad = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: value
        type: number
        value: 1
output:
    type: text
    formula: value
"#,
    );
    assert!(execute_module(&bad, &BTreeMap::new()).is_err());
}

#[test]
fn static_access_open_private_and_invalid() {
    let open = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
        access: open
output:
    type: number
    formula: x
"#,
    );
    validate_module(&open).unwrap();

    let private = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
        access: private
output:
    type: number
    formula: x
"#,
    );
    validate_module(&private).unwrap(); // readable from inside

    let controlled_src = r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
        access: controlled
"#;
    // `controlled` is only valid for `data` properties (which admit mutation);
    // `data` is not implemented in the MVP, so `static` only accepts `open`/`private`.
    assert!(parse_module(controlled_src).is_err());

    let invalid_src = r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
        access: restricted
"#;
    if let Ok(m) = parse_module(invalid_src) {
        assert!(validate_module(&m).is_err())
    }
}

#[test]
fn static_rejects_unsafe_reserved_and_duplicate_names() {
    for name in [
        "X", "1x", "-x", "x-", "x--x", "yes", "no", "if", "some", "none",
    ] {
        let src = format!(
            r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: {name}
        type: number
        value: 1
"#
        );
        assert!(validate_module(&module(&src)).is_err(), "{name}");
    }
}

#[test]
fn meloc_check_accepts_static_without_executing_output() {
    // covered at CLI; here ensure `validate_module` doesn't evaluate output
    let m = module(
        r#"doctype: meloc@0.1.0/module
name: t
static:
    -
        name: x
        type: number
        value: 1
output:
    type: number
    formula: x.add(1)
"#,
    );
    validate_module(&m).unwrap();
}
